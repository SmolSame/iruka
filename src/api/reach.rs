//! Which addresses of a server to try first. Some networks hand out IPv6 addresses that lead
//! nowhere. Such a connection does not fail, it hangs, and ureq tries one address after the
//! other: every video then waited many seconds. Browsers let both kinds race; so does this.
use parking_lot::Mutex;
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;

/// The head start IPv6 gets, as in RFC 8305 but for slower lines too.
const HEAD_START: Duration = Duration::from_millis(300);
const GIVE_UP: Duration = Duration::from_secs(2);
/// The user may move to another network.
const GOOD_FOR: Duration = Duration::from_secs(300);

#[derive(Debug, Default)]
pub struct Reachable(DefaultResolver);

impl Resolver for Reachable {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        let six = found.iter().find(|a| a.is_ipv6()).copied();
        let four = found.iter().find(|a| a.is_ipv4()).copied();
        let (Some(six), Some(four)) = (six, four) else { return Ok(found) };
        let six_first = six_works(six, four);
        let mut sorted = self.empty();
        for addr in found.iter().filter(|a| a.is_ipv6() == six_first).chain(found.iter().filter(|a| a.is_ipv6() != six_first)) {
            sorted.push(*addr);
        }
        Ok(sorted)
    }
}

/// Asked once in a while; requests made meanwhile wait for the same answer.
fn six_works(six: SocketAddr, four: SocketAddr) -> bool {
    static KNOWN: Mutex<Option<(bool, Instant)>> = Mutex::new(None);
    let mut known = KNOWN.lock();
    if let Some((works, at)) = *known {
        if at.elapsed() < GOOD_FOR {
            return works;
        }
    }
    let started = Instant::now();
    let works = wins(six, four);
    if crate::perf::on() {
        eprintln!("[net] IPv6 {} (found out in {:?})", if works { "works" } else { "does not answer, using IPv4" }, started.elapsed());
    }
    *known = Some((works, Instant::now()));
    works
}

/// Whether `six` answers within its head start, or `four` does not answer either.
fn wins(six: SocketAddr, four: SocketAddr) -> bool {
    let (tell, answer) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send(TcpStream::connect_timeout(&six, GIVE_UP).is_ok());
    });
    match answer.recv_timeout(HEAD_START) {
        Ok(true) => true,
        _ => TcpStream::connect_timeout(&four, GIVE_UP).is_err(),
    }
}

#[cfg(test)]
mod tests {
    use super::wins;
    use std::net::{SocketAddr, TcpListener};
    use std::time::{Duration, Instant};

    #[test]
    fn an_address_that_leads_nowhere_is_not_waited_for() {
        let open = TcpListener::bind("127.0.0.1:0").unwrap();
        let open = open.local_addr().map(|a| (open, a)).unwrap();
        // a private address nobody has: hangs, or is refused at once where there is no network
        let nowhere: SocketAddr = "10.255.255.1:443".parse().unwrap();
        let started = Instant::now();
        assert!(!wins(nowhere, open.1));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(wins(open.1, open.1));
        // neither answers: the order stays as it was
        let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(wins(closed, closed));
    }
}
