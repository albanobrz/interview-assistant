use crate::storage::companies::ResearchSource;
use reqwest::Client;
use scraper::{Html, Selector};
use std::collections::HashSet;
use std::time::Duration;
use tokio::task::JoinSet;
use url::Url;

const BROWSER_UA: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

const MAX_PAGES_TO_FETCH: usize = 5;
const MAX_CHARS_PER_PAGE: usize = 3200;

#[derive(Debug, Clone)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Debug, Clone)]
pub struct ResearchBundle {
    pub sources: Vec<ResearchSource>,
    pub context_text: String,
}

fn build_research_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent(BROWSER_UA)
        .build()
        .map_err(|e| format!("Failed to initialize web client: {e}"))
}

pub fn normalize_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else {
        format!("https://{trimmed}")
    };
    Url::parse(&with_scheme).ok().map(|u| u.to_string())
}

pub fn decode_ddg_url(href: &str) -> Option<String> {
    let normalized = if href.starts_with("//") {
        format!("https:{href}")
    } else if href.starts_with('/') {
        format!("https://duckduckgo.com{href}")
    } else {
        href.to_string()
    };

    let parsed = Url::parse(&normalized).ok()?;
    if parsed
        .host_str()
        .map(|h| h.contains("duckduckgo.com"))
        .unwrap_or(false)
    {
        for (k, v) in parsed.query_pairs() {
            if k == "uddg" {
                return normalize_url(&v);
            }
        }
        return None;
    }
    Some(parsed.to_string())
}

fn should_skip_fetch(url: &str) -> bool {
    let lower = url.to_lowercase();
    let blocked_domains = [
        "facebook.com",
        "instagram.com",
        "tiktok.com",
        "twitter.com",
        "x.com",
        "youtube.com",
        "linkedin.com/jobs",
        "linkedin.com/in",
        "glassdoor.com",
        "indeed.com",
        "pdf",
    ];
    blocked_domains.iter().any(|d| lower.contains(d))
}

async fn search_duckduckgo(client: &Client, query: &str) -> Vec<SearchHit> {
    let resp = client
        .post("https://html.duckduckgo.com/html/")
        .header("Accept", "text/html,application/xhtml+xml")
        .header("Accept-Language", "en-US,en;q=0.9")
        .form(&[("q", query)])
        .send()
        .await;

    let Ok(resp) = resp else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(html) = resp.text().await else {
        return Vec::new();
    };

    parse_ddg_html(&html)
}

pub fn parse_ddg_html(html: &str) -> Vec<SearchHit> {
    let doc = Html::parse_document(html);
    let result_sel = Selector::parse(".result").unwrap();
    let title_sel = Selector::parse("a.result__a").unwrap();
    let snippet_sel = Selector::parse(".result__snippet").unwrap();

    let mut hits = Vec::new();
    for node in doc.select(&result_sel) {
        let Some(link) = node.select(&title_sel).next() else {
            continue;
        };
        let Some(href) = link.value().attr("href") else {
            continue;
        };
        let Some(decoded_url) = decode_ddg_url(href) else {
            continue;
        };

        let title: String = link.text().collect::<Vec<_>>().join(" ");
        let title = collapse_whitespace(&title);
        if title.is_empty() {
            continue;
        }

        let snippet = node
            .select(&snippet_sel)
            .next()
            .map(|n| collapse_whitespace(&n.text().collect::<Vec<_>>().join(" ")))
            .unwrap_or_default();

        hits.push(SearchHit {
            title,
            url: decoded_url,
            snippet,
        });
    }
    hits
}

pub fn extract_readable_text(html: &str, max_chars: usize) -> String {
    let doc = Html::parse_document(html);
    // Prefer <main> or <article> when available; otherwise fall back to <body>
    let container_sel = Selector::parse("main, article").unwrap();
    let body_sel = Selector::parse("body").unwrap();
    let block_sel = Selector::parse("h1, h2, h3, h4, p, li").unwrap();

    let root = doc
        .select(&container_sel)
        .next()
        .or_else(|| doc.select(&body_sel).next());

    let Some(root) = root else {
        return String::new();
    };

    let mut out = String::new();
    let mut seen = HashSet::new();

    for el in root.select(&block_sel) {
        // Skip blocks that look like tiny nav items or scripts
        let raw_text: String = el.text().collect::<Vec<_>>().join(" ");
        let cleaned = collapse_whitespace(&raw_text);
        if cleaned.len() < 25 {
            continue;
        }
        if !seen.insert(cleaned.clone()) {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&cleaned);
        if out.len() >= max_chars {
            break;
        }
    }

    truncate_utf8(&out, max_chars)
}

async fn fetch_page_text(client: &Client, url: &str) -> Option<String> {
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(8))
        .header("Accept", "text/html,application/xhtml+xml")
        .send()
        .await
        .ok()?;

    if !resp.status().is_success() {
        return None;
    }

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !content_type.is_empty() && !content_type.contains("text/html") && !content_type.contains("text/plain") {
        return None;
    }

    let bytes = resp.bytes().await.ok()?;
    let slice = if bytes.len() > 450_000 {
        &bytes[..450_000]
    } else {
        &bytes[..]
    };
    let html = String::from_utf8_lossy(slice);
    let extracted = extract_readable_text(&html, MAX_CHARS_PER_PAGE);
    if extracted.len() < 120 {
        None
    } else {
        Some(extracted)
    }
}

pub async fn gather_company_research(
    company_name: &str,
    target_role: &str,
    company_url: Option<&str>,
) -> Result<ResearchBundle, String> {
    let client = build_research_client()?;

    let q1 = format!("\"{}\" official website products about", company_name.trim());
    let q2 = format!(
        "\"{}\" company culture values news \"{}\"",
        company_name.trim(),
        target_role.trim()
    );

    let (hits1, hits2) = tokio::join!(
        search_duckduckgo(&client, &q1),
        search_duckduckgo(&client, &q2)
    );

    let mut all_hits: Vec<SearchHit> = Vec::new();
    let mut seen_urls = HashSet::new();

    if let Some(raw_url) = company_url.and_then(normalize_url) {
        if seen_urls.insert(raw_url.clone()) {
            all_hits.push(SearchHit {
                title: format!("{} (Official Website)", company_name.trim()),
                url: raw_url,
                snippet: "User-provided official company website.".into(),
            });
        }
    }

    for hit in hits1.into_iter().chain(hits2.into_iter()) {
        if seen_urls.insert(hit.url.clone()) {
            all_hits.push(hit);
        }
        if all_hits.len() >= 10 {
            break;
        }
    }

    // Select up to MAX_PAGES_TO_FETCH fetchable URLs
    let fetch_candidates: Vec<(usize, String)> = all_hits
        .iter()
        .enumerate()
        .filter(|(_, h)| !should_skip_fetch(&h.url))
        .take(MAX_PAGES_TO_FETCH)
        .map(|(idx, h)| (idx, h.url.clone()))
        .collect();

    let mut join_set = JoinSet::new();
    for (idx, url) in fetch_candidates {
        let client_clone = client.clone();
        join_set.spawn(async move {
            let text = fetch_page_text(&client_clone, &url).await;
            (idx, text)
        });
    }

    let mut fetched_map: std::collections::HashMap<usize, String> = std::collections::HashMap::new();
    while let Some(res) = join_set.join_next().await {
        if let Ok((idx, Some(text))) = res {
            fetched_map.insert(idx, text);
        }
    }

    let mut sources = Vec::new();
    let mut context_parts = Vec::new();

    for (idx, hit) in all_hits.iter().enumerate() {
        let fetched_text = fetched_map.get(&idx);
        let was_fetched = fetched_text.is_some();

        if was_fetched || !hit.snippet.is_empty() {
            sources.push(ResearchSource {
                title: hit.title.clone(),
                url: hit.url.clone(),
                fetched: was_fetched,
            });
        }

        if let Some(full_text) = fetched_text {
            context_parts.push(format!(
                "### Source: {} ({})\nSnippet: {}\nExtracted Content:\n{}",
                hit.title, hit.url, hit.snippet, full_text
            ));
        } else if !hit.snippet.is_empty() {
            context_parts.push(format!(
                "### Search Result: {} ({})\nSnippet: {}",
                hit.title, hit.url, hit.snippet
            ));
        }
    }

    let context_text = if context_parts.is_empty() {
        "No live web pages could be fetched for this query. Rely carefully on well-known public facts about the company and any provided job description, and clearly note if the company is niche or private.".into()
    } else {
        context_parts.join("\n\n---\n\n")
    };

    Ok(ResearchBundle {
        sources,
        context_text,
    })
}

pub fn build_company_briefing_prompt(language: &str) -> String {
    format!(
        "You are an expert interview preparation researcher creating a crisp, scannable 1-page pre-interview briefing for a job candidate.\n\
        \n\
        REQUIREMENTS:\n\
        1. Write the ENTIRE briefing in {language}.\n\
        2. Ground facts in the provided web research and job description. Never invent fake revenue figures, fake recent events, or fake product names. If a company is small or limited info was found, focus on what IS known and highlight smart discovery questions.\n\
        3. Keep the company overview concise enough to read in 2 minutes before walking into the interview.\n\
        4. Structure the output in clean Markdown with these exact sections:\n\
           - `# [Company Name] — [Target Role] Briefing`\n\
           - `## 1. Company Snapshot` (What the company does, business model, main products/services, who their customers are)\n\
           - `## 2. Culture, Values & Key Highlights` (Work style, mission, recent launches/news or strategic direction)\n\
           - `## 3. Role Alignment & What to Emphasize` (What matters most for this target role and — if candidate career context is provided — the top 3 strengths/angles to highlight)\n\
           - `## 4. Questions to Ask — HR / Recruiter` (5 thoughtful, specific questions covering culture, hiring process, team dynamics, growth, and expectations)\n\
           - `## 5. Questions to Ask — Technical / Hiring Manager` (5 sharp, domain-specific questions tailored to this role, architecture/workflows, challenges, and success metrics in the first 90 days)\n\
        5. Return ONLY the clean Markdown briefing without outer code fences."
    )
}

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &s[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_duckduckgo_redirect_urls() {
        let raw = "//duckduckgo.com/l/?uddg=https%3A%2F%2Fstripe.com%2Fabout&rut=abc";
        assert_eq!(decode_ddg_url(raw).as_deref(), Some("https://stripe.com/about"));
    }

    #[test]
    fn normalizes_urls_without_scheme() {
        assert_eq!(
            normalize_url("stripe.com/docs").as_deref(),
            Some("https://stripe.com/docs")
        );
    }

    #[test]
    fn extracts_readable_paragraphs_from_html() {
        let html = r#"
            <html><body>
                <nav><p>Home</p></nav>
                <main>
                    <h1>About Acme Robotics</h1>
                    <p>Acme Robotics builds autonomous warehouse systems for global logistics teams.</p>
                </main>
            </body></html>
        "#;
        let text = extract_readable_text(html, 500);
        assert!(text.contains("autonomous warehouse systems"));
        assert!(!text.contains("Home"));
    }
}
