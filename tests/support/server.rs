//! A local TLS endpoint that serves fixture responses, and a CONNECT proxy that records its tunnels.

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use std::sync::OnceLock;

use rcgen::{BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair};
use rcgen::{KeyUsagePurpose, SanType};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tempfile::TempDir;

/// The certificates one test process serves: a CA and a leaf for `localhost` and `127.0.0.1` signed by it.
struct Material {
    ca_pem: String,
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
}

/// Generated once per test process, so no key is committed.
fn material() -> &'static Material {
    static MATERIAL: OnceLock<Material> = OnceLock::new();
    MATERIAL.get_or_init(|| {
        let ca_key = KeyPair::generate().expect("a CA key");
        let mut ca_params = CertificateParams::new(Vec::new()).expect("CA parameters");
        ca_params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        ca_params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        ca_params.distinguished_name.push(DnType::CommonName, "ocx-sdk test CA");
        let ca_cert = ca_params.self_signed(&ca_key).expect("the CA certificate");

        let leaf_key = KeyPair::generate().expect("a leaf key");
        let mut leaf_params = CertificateParams::new(vec!["localhost".to_owned()]).expect("leaf parameters");
        leaf_params
            .subject_alt_names
            .push(SanType::IpAddress(std::net::IpAddr::from([127, 0, 0, 1])));
        leaf_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        leaf_params.distinguished_name.push(DnType::CommonName, "localhost");
        let issuer = Issuer::new(ca_params, ca_key);
        let leaf_cert = leaf_params.signed_by(&leaf_key, &issuer).expect("the leaf certificate");
        Material {
            ca_pem: ca_cert.pem(),
            chain: vec![leaf_cert.der().clone()],
            key: PrivateKeyDer::try_from(leaf_key.serialize_der()).expect("the leaf key as PKCS#8"),
        }
    })
}

/// Where a route stops answering and holds the connection open until the client gives up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stall {
    #[default]
    Never,
    /// After the request, before any response byte.
    BeforeHeaders,
    /// After the response headers, before any body byte.
    AfterHeaders,
    /// After this many body bytes.
    AfterBytes(usize),
}

/// One canned response of the fixture server.
#[derive(Clone, Debug)]
pub struct Route {
    pub path: String,
    pub status: u16,
    pub body: Vec<u8>,
    /// A `Location` header, for redirect cases.
    pub location: Option<String>,
    pub stall: Stall,
}

impl Route {
    pub fn ok(path: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            path: path.to_owned(),
            status: 200,
            body: body.into(),
            location: None,
            stall: Stall::Never,
        }
    }

    /// A route that answers with `body` as far as `stall` allows, then goes silent.
    pub fn stalled(path: &str, body: impl Into<Vec<u8>>, stall: Stall) -> Self {
        Self {
            stall,
            ..Self::ok(path, body)
        }
    }

    pub fn status(path: &str, status: u16) -> Self {
        Self {
            path: path.to_owned(),
            status,
            body: Vec::new(),
            location: None,
            stall: Stall::Never,
        }
    }

    pub fn redirect(path: &str, location: &str) -> Self {
        Self {
            path: path.to_owned(),
            status: 302,
            body: Vec::new(),
            location: Some(location.to_owned()),
            stall: Stall::Never,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

type Counts = Arc<Mutex<HashMap<String, usize>>>;

/// A TLS server on `127.0.0.1` with a test certificate generated for this process.
pub struct FixtureServer {
    /// Holds the CA PEM [`FixtureServer::ca_bundle`] names; removed with the server.
    ca_dir: TempDir,
    addr: SocketAddr,
    counts: Counts,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl FixtureServer {
    /// Starts the server; `routes` is built from the server's own base URL, so a manifest can name its archives.
    pub fn start_with(routes: impl FnOnce(&str) -> Vec<Route>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind the fixture server");
        let addr = listener.local_addr().expect("the fixture server address");
        let routes: Vec<Route> = routes(&format!("https://127.0.0.1:{}", addr.port()));
        let config = Arc::new(tls_config());
        let counts = Counts::default();
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (counts, stop) = (counts.clone(), stop.clone());
            let routes = Arc::new(routes);
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    let (config, routes, counts) = (config.clone(), routes.clone(), counts.clone());
                    std::thread::spawn(move || {
                        let _ = serve_connection(stream, config, &routes, &counts);
                    });
                }
            })
        };
        let ca_dir = TempDir::new().expect("a directory for the CA bundle");
        std::fs::write(ca_dir.path().join("ca.pem"), &material().ca_pem).expect("write the CA bundle");
        Self {
            ca_dir,
            addr,
            counts,
            stop,
            thread: Some(thread),
        }
    }

    pub fn start(routes: Vec<Route>) -> Self {
        Self::start_with(|_| routes)
    }

    /// The `https` URL of `path` on this server.
    pub fn url(&self, path: &str) -> String {
        format!("https://127.0.0.1:{}{path}", self.addr.port())
    }

    /// The PEM bundle that trusts this server, for `Options::with_ca_bundle`.
    pub fn ca_bundle(&self) -> PathBuf {
        self.ca_dir.path().join("ca.pem")
    }

    /// How many requests for `path` the server has answered.
    pub fn requests(&self, path: &str) -> usize {
        lock(&self.counts).get(path).copied().unwrap_or(0)
    }
}

impl Drop for FixtureServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr); // wakes the blocked `accept`
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn tls_config() -> rustls::ServerConfig {
    let material = material();
    rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("the TLS protocol versions")
        .with_no_client_auth()
        .with_single_cert(material.chain.clone(), material.key.clone_key())
        .expect("the test certificate matches its key")
}

fn serve_connection(
    tcp: TcpStream,
    config: Arc<rustls::ServerConfig>,
    routes: &[Route],
    counts: &Counts,
) -> std::io::Result<()> {
    let connection = rustls::ServerConnection::new(config).map_err(std::io::Error::other)?;
    let mut tls = rustls::StreamOwned::new(connection, tcp);
    let mut reader = BufReader::new(&mut tls);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
    }
    let path = request_line.split_whitespace().nth(1).unwrap_or_default().to_owned();
    *lock(counts).entry(path.clone()).or_default() += 1;
    let (status, location, body, stall) = match routes.iter().find(|route| route.path == path) {
        Some(route) => (
            route.status,
            route.location.as_deref(),
            route.body.as_slice(),
            route.stall,
        ),
        None => (404, None, &[][..], Stall::Never),
    };
    let mut head = format!(
        "HTTP/1.1 {status} Fixture\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    if let Some(location) = location {
        head.push_str(&format!("Location: {location}\r\n"));
    }
    head.push_str("\r\n");
    drop(reader);
    if stall == Stall::BeforeHeaders {
        return hold_open(&mut tls);
    }
    tls.write_all(head.as_bytes())?;
    match stall {
        Stall::AfterHeaders => {
            tls.flush()?;
            return hold_open(&mut tls);
        }
        Stall::AfterBytes(sent) => {
            tls.write_all(body.get(..sent).unwrap_or(body))?;
            tls.flush()?;
            return hold_open(&mut tls);
        }
        Stall::Never | Stall::BeforeHeaders => {}
    }
    tls.write_all(body)?;
    tls.flush()?;
    tls.conn.send_close_notify();
    tls.flush()?;
    let _ = tls.sock.shutdown(Shutdown::Write);
    Ok(())
}

/// Blocks until the client closes the connection, which is what a client does once its own timeout fires.
fn hold_open(tls: &mut rustls::StreamOwned<rustls::ServerConnection, TcpStream>) -> std::io::Result<()> {
    use std::io::Read as _;
    let mut byte = [0_u8; 1];
    while tls.sock.read(&mut byte)? > 0 {}
    Ok(())
}

/// An HTTP CONNECT proxy that forwards to the fixture server and records each tunnel target.
pub struct ConnectProxy {
    addr: SocketAddr,
    tunnels: Arc<Mutex<Vec<String>>>,
}

impl ConnectProxy {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind the proxy");
        let addr = listener.local_addr().expect("the proxy address");
        let tunnels = Arc::new(Mutex::new(Vec::new()));
        let seen = tunnels.clone();
        // The thread ends with the test process; a proxy holds no state worth joining.
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let seen = seen.clone();
                std::thread::spawn(move || {
                    let _ = tunnel(stream, &seen);
                });
            }
        });
        Self { addr, tunnels }
    }

    /// The `http://127.0.0.1:<port>` proxy URL.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.addr.port())
    }

    /// The `host:port` target of every CONNECT the proxy received.
    pub fn tunnels(&self) -> Vec<String> {
        lock(&self.tunnels).clone()
    }
}

fn tunnel(client: TcpStream, seen: &Mutex<Vec<String>>) -> std::io::Result<()> {
    let mut reader = BufReader::new(client.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
    }
    let mut parts = request_line.split_whitespace();
    let (Some("CONNECT"), Some(target)) = (parts.next(), parts.next()) else {
        return (&client).write_all(b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n");
    };
    lock(seen).push(target.to_owned());
    let upstream = TcpStream::connect(target)?;
    (&client).write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
    let (mut up_read, mut down_write) = (upstream.try_clone()?, client.try_clone()?);
    let back = std::thread::spawn(move || {
        let _ = std::io::copy(&mut up_read, &mut down_write);
        let _ = down_write.shutdown(Shutdown::Write);
    });
    // `reader` may hold bytes the client sent right after the CONNECT head; it is the source of truth.
    let mut upstream_write = upstream;
    let _ = std::io::copy(&mut reader, &mut upstream_write);
    let _ = upstream_write.shutdown(Shutdown::Write);
    let _ = back.join();
    Ok(())
}
