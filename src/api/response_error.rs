use reqwest::{StatusCode, header::HeaderMap};

#[derive(Debug)]
pub struct ResponseError {
    pub status: StatusCode,
    pub retry_after: Option<u64>,
    /// Whether the answer was the API's JSON. A page from a router or proxy in front of the
    /// server, such as a 404 while the application is down, says nothing about the request.
    pub api: bool,
    message: String,
}

impl ResponseError {
    pub fn wrap(
        status: StatusCode,
        retry_after: Option<u64>,
        error: anyhow::Error,
    ) -> anyhow::Error {
        Self {
            status,
            retry_after,
            api: true,
            message: error.to_string(),
        }
        .into()
    }

    /// An answer that did not come from the API, which counts as an outage.
    pub fn foreign(
        status: StatusCode,
        retry_after: Option<u64>,
        error: anyhow::Error,
    ) -> anyhow::Error {
        Self {
            status,
            retry_after,
            api: false,
            message: error.to_string(),
        }
        .into()
    }

    /// Whether the answer only shows that the application was unreachable: a page from a router
    /// or proxy in front of it, such as a 404 while it is down, or a server error page.
    pub fn unreachable(&self) -> bool {
        !self.api
            && (self.status == StatusCode::NOT_FOUND
                || self.status.is_server_error()
                || self.status.is_success())
    }

    /// The response as an answer about the request, unless it only shows the server was down.
    pub fn answer(error: &anyhow::Error) -> Option<&Self> {
        error
            .downcast_ref::<Self>()
            .filter(|response| !response.unreachable())
    }

    pub fn retryable(&self) -> bool {
        self.unreachable()
            || self.status.is_success()
            || self.status.is_server_error()
            || self.status == StatusCode::TOO_MANY_REQUESTS
            || self.status == StatusCode::REQUEST_TIMEOUT
    }
}

impl std::fmt::Display for ResponseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ResponseError {}

pub fn retry_after(headers: &HeaderMap) -> Option<u64> {
    let value = headers.get(reqwest::header::RETRY_AFTER)?.to_str().ok()?;
    if let Ok(seconds) = value.trim().parse() {
        return Some(seconds);
    }
    let date = chrono::DateTime::parse_from_rfc2822(value).ok()?;
    Some((date.timestamp() - crate::request_age::now() as i64).max(0) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_after_accepts_seconds_and_http_dates() {
        let mut headers = HeaderMap::new();
        headers.insert(reqwest::header::RETRY_AFTER, "120".parse().unwrap());
        assert_eq!(retry_after(&headers), Some(120));
        headers.insert(
            reqwest::header::RETRY_AFTER,
            "Thu, 01 Jan 1970 00:00:00 GMT".parse().unwrap(),
        );
        assert_eq!(retry_after(&headers), Some(0));
        headers.insert(reqwest::header::RETRY_AFTER, "invalid".parse().unwrap());
        assert_eq!(retry_after(&headers), None);
    }
}
