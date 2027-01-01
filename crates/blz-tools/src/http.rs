//! Bloklayan HTTP istemcisi (rustls).
use crate::util::Outcome;
use reqwest::blocking::Client;
use std::time::Duration;

pub fn client(timeout: Option<Duration>) -> Outcome<Client> {
    Ok(Client::builder().timeout(timeout).user_agent("blz-tools").build()?)
}

pub fn get_text(client: &Client, url: &str) -> Outcome<String> {
    let res = client.get(url).send()?;
    let status = res.status();
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()).into());
    }
    Ok(res.text()?)
}
