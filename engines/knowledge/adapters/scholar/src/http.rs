//! The network: HTTPS GET with a generic client name and no personal details.

use futures::future::BoxFuture;
use http_body_util::{BodyExt, Empty};
use hyper::body::Bytes;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;

use crate::client::{Fetch, Reply};

/// What every request says it comes from (no contact details unless the person adds them).
pub const CLIENT_NAME: &str = "ElectroPaper-Reader/0.1";

/// Most bytes read of one answer (a large PDF).
const MOST: usize = 200 << 20;

/// HTTPS to the scholarly sources.
pub struct Http {
    client: Client<hyper_rustls::HttpsConnector<HttpConnector>, Empty<Bytes>>,
    agent: String,
}

impl Http {
    /// A client; `contact` (an address the person chose to give) is added to the client name.
    #[must_use]
    pub fn new(contact: Option<&str>) -> Self {
        let https = hyper_rustls::HttpsConnectorBuilder::new()
            .with_webpki_roots()
            .https_or_http()
            .enable_http1()
            .build();
        let agent = contact.map_or_else(
            || CLIENT_NAME.to_string(),
            |c| format!("{CLIENT_NAME} (mailto:{c})"),
        );
        Self {
            client: Client::builder(TokioExecutor::new()).build(https),
            agent,
        }
    }

    async fn fetch(&self, url: &str, hops: u8) -> Result<Reply, String> {
        let req = hyper::Request::get(url)
            .header("user-agent", &self.agent)
            .header(
                "accept",
                "application/json, application/atom+xml;q=0.9, */*;q=0.5",
            )
            .body(Empty::<Bytes>::new())
            .map_err(|e| e.to_string())?;
        let res = self.client.request(req).await.map_err(|e| e.to_string())?;
        let status = res.status().as_u16();
        if (300..400).contains(&status) && hops < 4 {
            let to = res
                .headers()
                .get("location")
                .and_then(|l| l.to_str().ok())
                .map(str::to_string);
            if let Some(to) = to {
                let next = if to.starts_with("http") {
                    to
                } else {
                    let origin: String = url.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
                    format!("{origin}{to}")
                };
                return Box::pin(self.fetch(&next, hops + 1)).await;
            }
        }
        let body = http_body_util::Limited::new(res.into_body(), MOST)
            .collect()
            .await
            .map_err(|e| e.to_string())?
            .to_bytes();
        Ok(Reply {
            status,
            body: body.to_vec(),
        })
    }
}

impl Fetch for Http {
    fn get<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<Reply, String>> {
        Box::pin(self.fetch(url, 0))
    }
}
