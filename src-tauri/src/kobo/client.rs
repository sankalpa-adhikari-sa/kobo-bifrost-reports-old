//! Talks to a KoboToolbox server. It happens here and not in the page because the server
//! does not allow requests from other origins, and so the token never reaches the page.

use std::time::Duration;

use reqwest::{Client, Response, StatusCode, header};
use serde_json::Value;
use url::Url;

use crate::error::{Error, Result};
use crate::photo::Photo;

/// Kobo gives at most this many submissions at a time.
const PAGE: usize = 1000;
/// Above this the server's own smaller copy of a photo is downloaded.
const LARGE_PHOTO: u64 = 1_500_000;
const LARGEST_PHOTO: u64 = 40_000_000;

#[derive(Clone)]
pub struct Kobo {
    http: Client,
    server: Url,
    token: String,
}

/// Turns what a person typed (`eu.kobotoolbox.org/#/projects`) into the server's address.
pub fn server_url(text: &str) -> Result<Url> {
    let text = text.trim();
    let bad = || Error::msg("That does not look like a server address. It should be like https://eu.kobotoolbox.org");
    let full = if text.contains("://") { text.to_owned() } else { format!("https://{text}") };
    let mut url = Url::parse(&full).map_err(|_| bad())?;
    let host = url.host_str().ok_or_else(bad)?.to_owned();
    let local = matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]");
    if !local && !host.contains('.') {
        return Err(bad());
    }
    match url.scheme() {
        "https" => {}
        "http" if local => {}
        // Over plain http anyone on the network could read the token.
        "http" => url.set_scheme("https").map_err(|_| bad())?,
        _ => return Err(bad()),
    }
    url.set_path("/");
    url.set_query(None);
    url.set_fragment(None);
    let _ = url.set_username("");
    let _ = url.set_password(None);
    Ok(url)
}

impl Kobo {
    pub fn new(server: &str, token: &str) -> Result<Self> {
        let token = token.trim().trim_start_matches("Token ").trim().to_owned();
        if token.is_empty() || !token.chars().all(|c| c.is_ascii_graphic()) {
            return Err(Error::msg("Paste your token first. It is a long line of letters and numbers."));
        }
        Ok(Self {
            // Redirects to another host lose the token (reqwest drops it), as form files need.
            http: Client::builder()
                .connect_timeout(Duration::from_secs(15))
                .timeout(Duration::from_secs(90))
                .user_agent(concat!("kobo-bifrost-reports/", env!("CARGO_PKG_VERSION")))
                .build()
                .map_err(Error::other)?,
            server: server_url(server)?,
            token,
        })
    }

    pub fn server(&self) -> &Url {
        &self.server
    }

    async fn send(&self, url: Url, query: &[(&str, String)], accept: &'static str) -> Result<Response> {
        let host = url.host_str().unwrap_or_default().to_owned();
        let mut last = None;
        // Connections drop often where this is used: try again before giving up.
        for attempt in 0..3u64 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(600 * attempt)).await;
            }
            let sent = self
                .http
                .get(url.clone())
                .query(query)
                .header(header::AUTHORIZATION, format!("Token {}", self.token))
                .header(header::ACCEPT, accept)
                .send()
                .await;
            match sent {
                Ok(r) if matches!(r.status().as_u16(), 429 | 502..=504) => {
                    last = Some(format!("{host} is busy right now. Try again in a few minutes."));
                }
                Ok(r) => return check(r, &host),
                Err(e) if e.is_builder() => return Err(Error::other(e.without_url())),
                Err(e) => {
                    log::warn!("request failed: {}", e.without_url());
                    last = Some(format!("Could not reach {host}. Check your internet connection and try again."));
                }
            }
        }
        Err(Error::Offline(last.unwrap_or_default()))
    }

    async fn json(&self, path: &str, query: &[(&str, String)]) -> Result<Value> {
        let url = self.server.join(path).map_err(Error::other)?;
        let mut query = query.to_vec();
        query.push(("format", "json".into()));
        let body = self
            .send(url, &query, "application/json")
            .await?
            .text()
            .await
            .map_err(|_| Error::Offline("The connection was lost while downloading. Try again.".into()))?;
        serde_json::from_str(&body).map_err(|_| {
            Error::msg("This address did not answer like a KoboToolbox server. Check the server you chose.")
        })
    }

    /// The name of the account the token belongs to.
    pub async fn username(&self) -> Result<String> {
        let me = self.json("me/", &[]).await?;
        me["username"].as_str().map(str::to_owned).ok_or(Error::BadToken)
    }

    /// Every form that can hold submissions.
    pub async fn forms(&self) -> Result<Vec<Value>> {
        let mut forms: Vec<Value> = Vec::new();
        loop {
            let page = self
                .json(
                    "api/v2/assets/",
                    &[
                        ("q", "asset_type:survey".into()),
                        ("ordering", "-date_modified".into()),
                        ("limit", "100".into()),
                        ("start", forms.len().to_string()),
                    ],
                )
                .await?;
            let results = page["results"].as_array().cloned().unwrap_or_default();
            let done = results.is_empty();
            forms.extend(results);
            if done || forms.len() as u64 >= page["count"].as_u64().unwrap_or(0) {
                return Ok(forms.into_iter().filter(|f| f["has_deployment"].as_bool() == Some(true)).collect());
            }
        }
    }

    pub async fn form(&self, uid: &str) -> Result<Value> {
        self.json(&format!("api/v2/assets/{}/", safe(uid)?), &[]).await
    }

    /// The files attached to a form, as (file name, address).
    pub async fn form_files(&self, uid: &str) -> Result<Vec<(String, String)>> {
        let page = self
            .json(
                &format!("api/v2/assets/{}/files/", safe(uid)?),
                &[("file_type", "form_media".into()), ("limit", "100".into())],
            )
            .await?;
        Ok(page["results"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| Some((f["metadata"]["filename"].as_str()?.to_owned(), f["content"].as_str()?.to_owned())))
            .collect())
    }

    /// The token goes along, so only to the server it is for.
    fn own(&self, address: &str) -> Result<Url> {
        let url = Url::parse(address).map_err(Error::other)?;
        if url.origin() == self.server.origin() {
            return Ok(url);
        }
        // An office's own server may call itself by another name than the one people use (`http`, an inner address).
        let at = url.path().find("/api/v2/").ok_or_else(|| Error::msg("The file is on another server."))?;
        let mut mine = self.server.join(&url.path()[at..]).map_err(Error::other)?;
        mine.set_query(url.query());
        Ok(mine)
    }

    pub async fn photo(&self, photo: &Photo) -> Result<Vec<u8>> {
        let mut answer = self.send(self.own(&photo.url)?, &[], "*/*").await?;
        // Its own photo knows which way up it is, so the smaller one is only for slow connections.
        if answer.content_length().is_none_or(|n| n > LARGE_PHOTO)
            && let Some(smaller) = &photo.smaller
        {
            drop(answer);
            answer = self.send(self.own(smaller)?, &[], "*/*").await?;
        }
        let lost = |_| Error::Offline("The connection was lost while downloading the photos. Try again.".into());
        let mut bytes = Vec::new();
        while let Some(part) = answer.chunk().await.map_err(lost)? {
            bytes.extend(part);
            if bytes.len() as u64 > LARGEST_PHOTO {
                return Err(Error::msg("The photo is too large."));
            }
        }
        Ok(bytes)
    }

    pub async fn file_text(&self, address: &str) -> Result<String> {
        let url = self.own(address)?;
        self.send(url, &[], "*/*").await?.text().await.map_err(|e| Error::Offline(e.without_url().to_string()))
    }

    /// All submissions, oldest first. `progress` gets how many have arrived and how many there are.
    pub async fn submissions(&self, uid: &str, mut progress: impl FnMut(usize, usize)) -> Result<Vec<Value>> {
        let path = format!("api/v2/assets/{}/data/", safe(uid)?);
        let mut rows: Vec<Value> = Vec::new();
        loop {
            let page = self
                .json(
                    &path,
                    &[("limit", PAGE.to_string()), ("start", rows.len().to_string()), ("sort", r#"{"_id":1}"#.into())],
                )
                .await?;
            let Some(results) = page["results"].as_array() else {
                return Err(Error::msg("KoboToolbox did not send the submissions. Try again later."));
            };
            let total = page["count"].as_u64().unwrap_or(0) as usize;
            rows.extend(results.iter().cloned());
            progress(rows.len(), total.max(rows.len()));
            if results.is_empty() || rows.len() >= total {
                return Ok(rows);
            }
        }
    }
}

fn check(r: Response, host: &str) -> Result<Response> {
    match r.status() {
        s if s.is_success() => Ok(r),
        StatusCode::UNAUTHORIZED => Err(Error::BadToken),
        StatusCode::FORBIDDEN => Err(Error::msg(
            "Your KoboToolbox account is not allowed to see this form's submissions. Ask the form's owner to share it with you.",
        )),
        StatusCode::NOT_FOUND => Err(Error::msg(
            "KoboToolbox could not find this form. It may have been deleted, or is no longer shared with you.",
        )),
        s if s.is_server_error() => Err(Error::Offline(format!("{host} has a problem right now. Try again later."))),
        s => Err(Error::msg(format!("{host} refused the request ({}).", s.as_u16()))),
    }
}

/// Form ids go into addresses, so nothing but letters and digits.
fn safe(uid: &str) -> Result<&str> {
    if !uid.is_empty() && uid.chars().all(|c| c.is_ascii_alphanumeric()) {
        Ok(uid)
    } else {
        Err(Error::msg("Choose a form first."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_typed_addresses() {
        for (typed, url) in [
            ("eu.kobotoolbox.org", "https://eu.kobotoolbox.org/"),
            (" http://kf.kobotoolbox.org/#/projects/home ", "https://kf.kobotoolbox.org/"),
            ("https://me:pw@kobo.example.org/api/v2/?x=1", "https://kobo.example.org/"),
            ("http://127.0.0.1:8123", "http://127.0.0.1:8123/"),
        ] {
            assert_eq!(server_url(typed).unwrap().as_str(), url);
        }
        for typed in ["", "kobo", "ftp://x.org", "file:///etc/passwd"] {
            assert!(server_url(typed).is_err(), "{typed}");
        }
    }

    #[test]
    fn refuses_odd_ids_and_tokens() {
        assert!(safe("aBc123").is_ok());
        assert!(safe("../me").is_err());
        assert!(Kobo::new("eu.kobotoolbox.org", " \n").is_err());
        assert!(Kobo::new("eu.kobotoolbox.org", "ab\ncd").is_err());
    }

    #[test]
    fn files_only_come_from_the_chosen_server() {
        let kobo = Kobo::new("eu.kobotoolbox.org", "abc").unwrap();
        let own = |address: &str| kobo.own(address).map(String::from).ok();
        let photo = "https://eu.kobotoolbox.org/api/v2/assets/a/data/1/attachments/att1/?x=1";
        for server in ["https://eu.kobotoolbox.org", "http://eu.kobotoolbox.org", "http://10.0.0.7:8080/kf"] {
            let address = photo.replace("https://eu.kobotoolbox.org", server);
            assert_eq!(own(&address).as_deref(), Some(photo));
        }
        assert_eq!(own("https://example.org/media/photo.jpg"), None);
        assert_eq!(own("photo.jpg"), None);
    }
}
