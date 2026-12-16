//! The HTTPS client: https only, five redirects at most, proxy from the options snapshot, CA bundle replaces roots.

use std::ffi::OsString;
use std::time::Duration;

use ureq::Agent;
use ureq::tls::{Certificate, PemItem, RootCerts, TlsConfig, TlsProvider, parse_pem};

use super::Error;
use super::error::{display_url, has_userinfo};
use super::seam::Resolved;

/// Proxy variables in precedence order; the lower-case spelling wins over the upper-case one.
/// `HTTP_PROXY` is deliberately absent: every request this client makes is https.
const PROXY_VARIABLES: [&str; 4] = ["https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"];
const NO_PROXY_VARIABLES: [&str; 2] = ["no_proxy", "NO_PROXY"];

/// The deadlines of one transfer, fixed inside the crate; tests pass shorter ones.
#[derive(Clone, Copy, Debug)]
pub(super) struct Timeouts {
    /// From the request to the end of the response headers.
    pub(super) response: Duration,
    /// Between two reads of the body: a transfer that makes no progress for this long ends.
    pub(super) read: Duration,
    /// The whole call, redirects and body included.
    pub(super) total: Duration,
}

impl Timeouts {
    pub(super) const DEFAULT: Self = Self {
        response: Duration::from_secs(30),
        read: Duration::from_secs(30),
        total: Duration::from_secs(15 * 60),
    };
}

pub(super) struct Client {
    direct: Agent,
    /// The proxied agent and the `NO_PROXY` entries that bypass it.
    proxied: Option<(Agent, Vec<String>)>,
}

impl Client {
    pub(super) fn new(resolved: &Resolved) -> Result<Self, Error> {
        Self::with_timeouts(resolved, Timeouts::DEFAULT)
    }

    pub(super) fn with_timeouts(resolved: &Resolved, timeouts: Timeouts) -> Result<Self, Error> {
        require_https(&resolved.dist_url)?;
        if let Some(mirror) = &resolved.mirror_url {
            require_https(mirror)?;
        }
        let tls = tls_config(resolved)?;
        let proxied = match proxy_url(&resolved.environment)? {
            Some((variable, url)) => {
                // The value may carry credentials, and the parser's message may echo it: say neither.
                let proxy = ureq::Proxy::new(&url).map_err(|_| Error::Proxy {
                    variable: variable.to_owned(),
                    reason: "the value is not a proxy URL such as http://host:port".to_owned(),
                })?;
                Some((
                    agent(&tls, Some(proxy), timeouts),
                    no_proxy_entries(&resolved.environment),
                ))
            }
            None => None,
        };
        Ok(Self {
            direct: agent(&tls, None, timeouts),
            proxied,
        })
    }

    /// Sends one GET. Statuses of 400 and above come back as [`Error::Http`].
    pub(super) fn get(&self, url: &str) -> Result<ureq::http::Response<ureq::Body>, Error> {
        require_https(url)?;
        let agent = match &self.proxied {
            Some((agent, bypass)) if !host_of(url).is_some_and(|host| bypassed(bypass, host)) => agent,
            _ => &self.direct,
        };
        agent.get(url).call().map_err(|error| network_error(url, error))
    }
}

/// Maps a `ureq` failure of a request for `url` to a bootstrap error whose text names no userinfo, query or fragment.
pub(super) fn network_error(url: &str, error: ureq::Error) -> Error {
    match error {
        ureq::Error::StatusCode(status) => Error::Http {
            url: display_url(url),
            status,
        },
        // `https_only` also stops a redirect to `http`: final, not a transport failure.
        ureq::Error::RequireHttpsOnly(refused) => Error::NotHttps {
            url: display_url(&refused),
        },
        // `BadUri` quotes the whole offending URI, query and all, in its text; keep the variant (the retry check
        // reads it) and withhold the text.
        ureq::Error::BadUri(_) => Error::Network {
            url: display_url(url),
            source: Box::new(ureq::Error::BadUri(format!(
                "{}: the text of the offending URI is withheld",
                display_url(url)
            ))),
        },
        other => Error::Network {
            url: display_url(url),
            source: Box::new(other),
        },
    }
}

/// Whether a `ureq` failure is one a repeat request can cure. A refused redirect, a redirect loop, a bad URI or
/// proxy and a TLS or certificate failure give the same answer again.
pub(super) fn is_transport(error: &ureq::Error) -> bool {
    use ureq::Error::{ConnectProxyFailed, ConnectionFailed, HostNotFound, Io, Protocol, Timeout};
    matches!(
        error,
        Io(_) | Timeout(_) | HostNotFound | ConnectionFailed | Protocol(_) | ConnectProxyFailed(_)
    )
}

/// `https` only, and no user name or password in the URL.
pub(super) fn require_https(url: &str) -> Result<(), Error> {
    match url.get(..8) {
        Some(prefix) if prefix.eq_ignore_ascii_case("https://") => {}
        _ => return Err(Error::NotHttps { url: display_url(url) }),
    }
    if has_userinfo(url) {
        return Err(Error::UrlCredentials { url: display_url(url) });
    }
    Ok(())
}

/// `proxy` is explicit even when `None`: ureq's default would read the process environment.
fn agent(tls: &TlsConfig, proxy: Option<ureq::Proxy>, timeouts: Timeouts) -> Agent {
    Agent::new_with_config(
        Agent::config_builder()
            .https_only(true)
            .max_redirects(5)
            .proxy(proxy)
            .tls_config(tls.clone())
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_recv_response(Some(timeouts.response))
            .timeout_per_read(Some(timeouts.read))
            .timeout_global(Some(timeouts.total))
            .build(),
    )
}

fn tls_config(resolved: &Resolved) -> Result<TlsConfig, Error> {
    let roots = match &resolved.ca_bundle {
        None => RootCerts::PlatformVerifier,
        Some(path) => {
            let unusable = |reason: String| Error::CaBundle {
                path: path.into(),
                reason,
            };
            let pem = std::fs::read(path).map_err(|error| unusable(error.to_string()))?;
            let certs = parse_pem(&pem)
                .filter_map(|item| match item {
                    Ok(PemItem::Certificate(cert)) => Some(Ok(cert)),
                    Ok(_) => None,
                    Err(error) => Some(Err(error)),
                })
                .collect::<Result<Vec<Certificate<'static>>, _>>()
                .map_err(|error| unusable(format!("it is not valid PEM: {error}")))?;
            if certs.is_empty() {
                return Err(unusable("it holds no certificate".to_owned()));
            }
            RootCerts::new_with_certs(&certs)
        }
    };
    Ok(TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(roots)
        .build())
}

fn lookup<'a>(environment: &'a [(OsString, OsString)], name: &str) -> Option<&'a str> {
    // The last entry wins, as in `Options::variable`.
    environment
        .iter()
        .rev()
        .find(|(key, _)| key == name)
        .and_then(|(_, value)| value.to_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// The proxy variable that applies and its value; only `http` and `https` proxies are supported.
pub(super) fn proxy_url(environment: &[(OsString, OsString)]) -> Result<Option<(&'static str, String)>, Error> {
    for name in PROXY_VARIABLES {
        let Some(value) = lookup(environment, name) else {
            continue;
        };
        if let Some((scheme, _)) = value.split_once("://")
            && !scheme.eq_ignore_ascii_case("http")
            && !scheme.eq_ignore_ascii_case("https")
        {
            return Err(Error::Proxy {
                variable: name.to_owned(),
                reason: format!("the `{scheme}` scheme is not supported; use an http or https proxy"),
            });
        }
        return Ok(Some((name, value.to_owned())));
    }
    Ok(None)
}

pub(super) fn no_proxy_entries(environment: &[(OsString, OsString)]) -> Vec<String> {
    NO_PROXY_VARIABLES
        .iter()
        .find_map(|name| lookup(environment, name))
        .map(|list| {
            list.split(',')
                .map(|entry| entry.trim().to_ascii_lowercase())
                .filter(|entry| !entry.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// `*` bypasses everything; other entries match the host itself or any subdomain. A port is ignored.
pub(super) fn bypassed(entries: &[String], host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    entries.iter().any(|entry| {
        let entry = entry.split(':').next().unwrap_or_default();
        let entry = entry.trim_start_matches('*').trim_start_matches('.');
        entry.is_empty() && entries.iter().any(|all| all == "*")
            || !entry.is_empty() && (host == entry || host.ends_with(&format!(".{entry}")))
    })
}

fn host_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit('@').next()?;
    if let Some(bracketed) = authority.strip_prefix('[') {
        return bracketed.split(']').next();
    }
    authority.split(':').next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
    }

    #[test]
    fn host_of_strips_userinfo_port_and_brackets() {
        assert_eq!(host_of("https://u:p@Example.com:8443/a?b"), Some("Example.com"));
        assert_eq!(host_of("https://[::1]:1/x"), Some("::1"));
    }

    #[test]
    fn bypass_matches_suffixes_only_on_label_boundaries() {
        let entries = no_proxy_entries(&env(&[("NO_PROXY", ".a.invalid, b.invalid:443")]));
        assert!(bypassed(&entries, "x.a.invalid"));
        assert!(bypassed(&entries, "b.invalid"));
        assert!(!bypassed(&entries, "xb.invalid"));
    }
}
