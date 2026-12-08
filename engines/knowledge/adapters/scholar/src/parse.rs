//! What each source answers, read into one shape (`Work`). Pure: JSON or Atom in, works out.

use ep_knowledge_contract::{ScholarName, Work, WorkIds, WorkLinks};
use serde_json::Value;

fn s(v: &Value) -> Option<String> {
    v.as_str().map(crate::squash).filter(|x| !x.is_empty())
}

fn year(v: &Value) -> Option<u32> {
    v.as_u64()
        .and_then(|y| u32::try_from(y).ok())
        .or_else(|| v.as_str().and_then(|y| y.get(..4)?.parse().ok()))
        .filter(|y| (1500..=2200).contains(y))
}

fn count(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|c| u32::try_from(c).ok())
}

/// A DOI without its address, lowercase.
#[must_use]
pub fn clean_doi(d: &str) -> String {
    let d = d.trim();
    let lower = d.to_lowercase();
    for p in [
        "https://doi.org/",
        "http://doi.org/",
        "https://dx.doi.org/",
        "doi:",
    ] {
        if let Some(rest) = lower.strip_prefix(p) {
            return rest.trim().to_string();
        }
    }
    lower
}

/// An arXiv id without address or version: `2111.12066`.
#[must_use]
pub fn clean_arxiv(a: &str) -> String {
    let a = a.trim();
    let a = a
        .rsplit_once("/abs/")
        .or_else(|| a.rsplit_once("/pdf/"))
        .map_or(a, |(_, r)| r);
    let a = a.trim_start_matches("arXiv:").trim_start_matches("arxiv:");
    let a = a.trim_end_matches(".pdf");
    match a.rfind('v') {
        Some(i) if i > 0 && a[i + 1..].chars().all(|c| c.is_ascii_digit()) && i + 1 < a.len() => {
            a[..i].to_string()
        }
        _ => a.to_string(),
    }
}

fn with_doi(mut w: Work) -> Work {
    if let Some(d) = &w.ids.doi {
        w.links.doi = Some(format!("https://doi.org/{d}"));
    }
    w
}

/// An OpenAlex work.
#[must_use]
pub fn openalex(v: &Value) -> Option<Work> {
    let title = s(&v["title"]).or_else(|| s(&v["display_name"]))?;
    let ids = WorkIds {
        doi: s(&v["doi"]).map(|d| clean_doi(&d)),
        openalex: s(&v["id"]).map(|i| i.rsplit('/').next().unwrap_or(&i).to_string()),
        pmid: s(&v["ids"]["pmid"]).map(|i| i.rsplit('/').next().unwrap_or(&i).to_string()),
        pmcid: s(&v["ids"]["pmcid"]).map(|i| {
            i.trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or(&i)
                .to_string()
        }),
        arxiv: v["locations"].as_array().and_then(|l| {
            l.iter()
                .filter_map(|x| s(&x["landing_page_url"]))
                .find(|u| u.contains("arxiv.org/abs/"))
                .map(|u| clean_arxiv(&u))
        }),
        s2: None,
    };
    let authors = v["authorships"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| s(&a["author"]["display_name"]))
        .collect();
    let best = &v["best_oa_location"];
    let pdf = s(&best["pdf_url"]).or_else(|| {
        s(&v["open_access"]["oa_url"]).filter(|u| {
            std::path::Path::new(u)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        })
    });
    Some(with_doi(Work {
        ids,
        title,
        authors,
        venue: s(&v["primary_location"]["source"]["display_name"]),
        year: year(&v["publication_year"]),
        r#abstract: inverted_abstract(&v["abstract_inverted_index"]),
        links: WorkLinks {
            pdf,
            doi: None,
            page: s(&v["primary_location"]["landing_page_url"]).or_else(|| s(&v["id"])),
        },
        open_access: v["open_access"]["is_oa"].as_bool().unwrap_or(false),
        cited_by: count(&v["cited_by_count"]),
        sources: vec![ScholarName::OpenAlex],
    }))
}

/// OpenAlex keeps abstracts as word → positions.
fn inverted_abstract(v: &Value) -> Option<String> {
    let m = v.as_object()?;
    let mut words: Vec<(u64, &str)> = vec![];
    for (w, at) in m {
        for p in at
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
        {
            words.push((p, w));
        }
    }
    words.sort_unstable();
    let t = words.iter().map(|(_, w)| *w).collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then_some(t)
}

/// OpenAlex lists: `{ results: [...] }`.
#[must_use]
pub fn openalex_list(v: &Value) -> Vec<Work> {
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(openalex)
        .collect()
}

/// OpenAlex ids of related works (`related_works`).
#[must_use]
pub fn openalex_related(v: &Value) -> Vec<String> {
    v["related_works"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            x.as_str()
                .map(|i| i.rsplit('/').next().unwrap_or(i).to_string())
        })
        .collect()
}

/// A Semantic Scholar paper.
#[must_use]
pub fn s2(v: &Value) -> Option<Work> {
    let title = s(&v["title"])?;
    let x = &v["externalIds"];
    let ids = WorkIds {
        doi: s(&x["DOI"]).map(|d| clean_doi(&d)),
        arxiv: s(&x["ArXiv"]).map(|a| clean_arxiv(&a)),
        openalex: None,
        s2: s(&v["paperId"]),
        pmid: s(&x["PubMed"]),
        pmcid: s(&x["PubMedCentral"]).map(|p| {
            if p.starts_with("PMC") {
                p
            } else {
                format!("PMC{p}")
            }
        }),
    };
    let pdf = s(&v["openAccessPdf"]["url"]);
    Some(with_doi(Work {
        ids,
        title,
        authors: v["authors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| s(&a["name"]))
            .collect(),
        venue: s(&v["venue"]),
        year: year(&v["year"]),
        r#abstract: s(&v["abstract"]),
        open_access: pdf.is_some() || v["isOpenAccess"].as_bool().unwrap_or(false),
        links: WorkLinks {
            pdf,
            doi: None,
            page: s(&v["url"]),
        },
        cited_by: count(&v["citationCount"]),
        sources: vec![ScholarName::SemanticScholar],
    }))
}

/// Semantic Scholar lists: `{ data: [...] }` of papers, of `{ citingPaper }`, or
/// `{ recommendedPapers: [...] }`.
#[must_use]
pub fn s2_list(v: &Value) -> Vec<Work> {
    let items = v["data"]
        .as_array()
        .or_else(|| v["recommendedPapers"].as_array());
    items
        .into_iter()
        .flatten()
        .filter_map(|x| {
            if x["citingPaper"].is_object() {
                s2(&x["citingPaper"])
            } else {
                s2(x)
            }
        })
        .collect()
}

/// A Crossref work (`message` of `/works/{doi}`, or an item of a search).
#[must_use]
pub fn crossref(v: &Value) -> Option<Work> {
    let title = v["title"].as_array().and_then(|t| t.first()).and_then(s)?;
    let authors = v["author"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| match (s(&a["given"]), s(&a["family"])) {
            (Some(g), Some(f)) => Some(format!("{g} {f}")),
            (None, Some(f)) => Some(f),
            _ => s(&a["name"]),
        })
        .collect();
    let issued = &v["issued"]["date-parts"][0][0];
    let pdf = v["link"].as_array().into_iter().flatten().find_map(|l| {
        (l["content-type"].as_str() == Some("application/pdf")
            && l["intended-application"].as_str() != Some("text-mining"))
        .then(|| s(&l["URL"]))
        .flatten()
    });
    let open = v["license"].as_array().into_iter().flatten().any(|l| {
        l["URL"]
            .as_str()
            .is_some_and(|u| u.contains("creativecommons.org"))
    });
    Some(with_doi(Work {
        ids: WorkIds {
            doi: s(&v["DOI"]).map(|d| clean_doi(&d)),
            ..WorkIds::default()
        },
        title,
        authors,
        venue: v["container-title"]
            .as_array()
            .and_then(|t| t.first())
            .and_then(s),
        year: year(issued),
        r#abstract: s(&v["abstract"]).map(|a| crate::squash(&strip_tags(&a))),
        open_access: open,
        links: WorkLinks {
            pdf: if open { pdf } else { None },
            doi: None,
            page: s(&v["URL"]),
        },
        cited_by: count(&v["is-referenced-by-count"]),
        sources: vec![ScholarName::Crossref],
    }))
}

/// Crossref: `{ message: work }` or `{ message: { items: [...] } }`.
#[must_use]
pub fn crossref_list(v: &Value) -> Vec<Work> {
    let m = &v["message"];
    match m["items"].as_array() {
        Some(items) => items.iter().filter_map(crossref).collect(),
        None => crossref(m).into_iter().collect(),
    }
}

/// A Europe PMC result (`resultType=core`).
#[must_use]
pub fn europepmc(v: &Value) -> Option<Work> {
    let title = s(&v["title"]).map(|t| t.trim_end_matches('.').to_string())?;
    let urls = v["fullTextUrlList"]["fullTextUrl"].as_array();
    let pdf = urls.into_iter().flatten().find_map(|u| {
        (u["documentStyle"].as_str() == Some("pdf")
            && u["availabilityCode"]
                .as_str()
                .is_some_and(|c| c == "OA" || c == "F"))
        .then(|| s(&u["url"]))
        .flatten()
    });
    let authors = v["authorList"]["author"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter_map(|a| s(&a["fullName"]))
                .collect::<Vec<_>>()
        })
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| {
            v["authorString"]
                .as_str()
                .unwrap_or_default()
                .trim_end_matches('.')
                .split(", ")
                .map(str::to_string)
                .filter(|a| !a.is_empty())
                .collect()
        });
    let pmcid = s(&v["pmcid"]);
    Some(with_doi(Work {
        ids: WorkIds {
            doi: s(&v["doi"]).map(|d| clean_doi(&d)),
            pmid: s(&v["pmid"]),
            pmcid: pmcid.clone(),
            ..WorkIds::default()
        },
        title,
        authors,
        venue: s(&v["journalInfo"]["journal"]["title"]).or_else(|| s(&v["journalTitle"])),
        year: year(&v["pubYear"]),
        r#abstract: s(&v["abstractText"]).map(|a| crate::squash(&strip_tags(&a))),
        open_access: v["isOpenAccess"].as_str() == Some("Y"),
        links: WorkLinks {
            pdf,
            doi: None,
            page: s(&v["pmid"]).map(|p| format!("https://europepmc.org/article/MED/{p}")),
        },
        cited_by: count(&v["citedByCount"]),
        sources: vec![ScholarName::EuropePmc],
    }))
}

/// Europe PMC: `{ resultList: { result: [...] } }`.
#[must_use]
pub fn europepmc_list(v: &Value) -> Vec<Work> {
    v["resultList"]["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(europepmc)
        .collect()
}

/// Wikipedia's search (`generator=search`, `prop=extracts|info`), in the search's order; pages
/// without an introduction are left out.
#[must_use]
pub fn wikipedia(v: &Value) -> Vec<Work> {
    let mut pages: Vec<&Value> = v["query"]["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["missing"].as_bool() != Some(true))
        .collect();
    pages.sort_by_key(|p| p["index"].as_u64().unwrap_or(u64::MAX));
    pages
        .into_iter()
        .filter_map(|p| {
            let title = p["title"].as_str()?.trim().to_string();
            let intro = p["extract"].as_str().map(str::trim).unwrap_or_default();
            if title.is_empty() || intro.is_empty() {
                return None;
            }
            let page = p["fullurl"].as_str().map(str::to_string).or_else(|| {
                Some(format!(
                    "https://en.wikipedia.org/wiki/{}",
                    title.replace(' ', "_")
                ))
            });
            Some(Work {
                title,
                r#abstract: Some(intro.to_string()),
                links: WorkLinks {
                    page,
                    ..WorkLinks::default()
                },
                open_access: true,
                sources: vec![ScholarName::Wikipedia],
                ..Work::default()
            })
        })
        .collect()
}

/// arXiv's Atom feed.
#[must_use]
pub fn arxiv(xml: &str) -> Vec<Work> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    let mut out = vec![];
    let mut cur: Option<Work> = None;
    let mut path: Vec<String> = vec![];
    let mut text = String::new();
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.name().as_ref().to_string();
                if name == "entry" {
                    cur = Some(Work {
                        sources: vec![ScholarName::Arxiv],
                        open_access: true,
                        ..Work::default()
                    });
                }
                path.push(name);
                text.clear();
            }
            Ok(Event::Empty(e)) => {
                let name = e.name().as_ref().to_string();
                if name == "link"
                    && let Some(w) = cur.as_mut()
                {
                    let attr = |k: &str| {
                        e.attributes()
                            .flatten()
                            .find(|a| a.key.as_ref() == k)
                            .map(|a| a.value.to_string())
                    };
                    if attr("title").as_deref() == Some("pdf") {
                        w.links.pdf = attr("href");
                    }
                }
            }
            Ok(Event::Text(t)) => text.push_str(t.as_ref()),
            Ok(Event::GeneralRef(t)) => {
                let name = t.as_ref().to_string();
                text.push_str(match name.as_str() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => "",
                });
            }
            Ok(Event::End(_)) => {
                let name = path.pop().unwrap_or_default();
                let parent = path.last().map(String::as_str);
                if let Some(w) = cur.as_mut() {
                    let t = crate::squash(&text);
                    match (name.as_str(), parent) {
                        ("id", Some("entry")) => {
                            w.ids.arxiv = Some(clean_arxiv(&t));
                            w.links.page = Some(t);
                        }
                        ("title", Some("entry")) => w.title = t,
                        ("summary", Some("entry")) => {
                            w.r#abstract = Some(t).filter(|a| !a.is_empty());
                        }
                        ("published", Some("entry")) => w.year = year(&Value::String(t)),
                        ("name", Some("author")) => w.authors.push(t),
                        ("arxiv:doi", Some("entry")) => w.ids.doi = Some(clean_doi(&t)),
                        ("arxiv:journal_ref", Some("entry")) => w.venue = Some(t),
                        _ => {}
                    }
                }
                if name == "entry"
                    && let Some(w) = cur.take()
                    && !w.title.is_empty()
                    && w.ids.arxiv.is_some()
                {
                    out.push(with_doi(w));
                }
                text.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for c in s.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// Two descriptions of one work made into one: the first wins, the second fills gaps.
#[must_use]
pub fn merge(mut first: Work, second: Work) -> Work {
    let ids = &mut first.ids;
    ids.doi = ids.doi.take().or(second.ids.doi);
    ids.arxiv = ids.arxiv.take().or(second.ids.arxiv);
    ids.openalex = ids.openalex.take().or(second.ids.openalex);
    ids.s2 = ids.s2.take().or(second.ids.s2);
    ids.pmid = ids.pmid.take().or(second.ids.pmid);
    ids.pmcid = ids.pmcid.take().or(second.ids.pmcid);
    if first.title.is_empty() {
        first.title = second.title;
    }
    if first.authors.is_empty() {
        first.authors = second.authors;
    }
    first.venue = first.venue.or(second.venue);
    first.year = first.year.or(second.year);
    first.r#abstract = first.r#abstract.or(second.r#abstract);
    first.links.pdf = first.links.pdf.or(second.links.pdf);
    first.links.doi = first.links.doi.or(second.links.doi);
    first.links.page = first.links.page.or(second.links.page);
    first.open_access |= second.open_access;
    first.cited_by = match (first.cited_by, second.cited_by) {
        (Some(one), Some(other)) => Some(one.max(other)),
        (one, other) => one.or(other),
    };
    for src in second.sources {
        if !first.sources.contains(&src) {
            first.sources.push(src);
        }
    }
    with_doi(first)
}

/// Whether a found work is the one a reference names: ≥ 0.9 of the title's words, the year within
/// one when both are known.
#[must_use]
pub fn same_work(title: &str, year: Option<u32>, work: &Work) -> bool {
    let words = |t: &str| -> Vec<String> {
        t.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect()
    };
    let wanted = words(title);
    let found = words(&work.title);
    if wanted.is_empty() || found.is_empty() {
        return false;
    }
    let shared =
        |one: &[String], other: &[String]| one.iter().filter(|t| other.contains(t)).count();
    #[allow(clippy::cast_precision_loss)]
    let ratio = (shared(&wanted, &found) as f32 / wanted.len() as f32)
        .min(shared(&found, &wanted) as f32 / found.len() as f32);
    let years = match (year, work.year) {
        (Some(one), Some(other)) => one.abs_diff(other) <= 1,
        _ => true,
    };
    ratio >= 0.9 && years
}
