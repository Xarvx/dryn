// SPDX-License-Identifier: Zlib

//! Downloads the template of this version of Dryn from its releases on GitHub.

use std::io::Read;
use std::path::Path;
use std::time::Duration;

use dryn_pack::{Published, TEMPLATES_KEY, Target};
use reqwest::StatusCode;
use reqwest::blocking::Client;

const RELEASES: &str = "https://github.com/Xarvx/dryn/releases/download";

/// Largest template that is downloaded.
const MAX_ARCHIVE: u64 = 128 * 1024 * 1024;
/// Largest list of hashes, or signature.
const MAX_LIST: u64 = 64 * 1024;

/// What to do when there is nothing to download.
const HELP: &str =
    "\n  help: with the source code of Dryn, `cargo xtask template` makes the template";

fn get(client: &Client, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    // The error says the address, and why in what caused it.
    let wrong = |e: reqwest::Error| {
        let mut text = e.to_string();
        let mut cause = std::error::Error::source(&e);
        while let Some(e) = cause {
            text.extend([": ", &e.to_string()]);
            cause = e.source();
        }
        format!("cannot download the template: {text}\n  help: check the connection and try again")
    };
    let response = client.get(url).send().map_err(wrong)?;
    if response.status() == StatusCode::NOT_FOUND {
        let version = env!("CARGO_PKG_VERSION");
        return Err(format!("no template is published for Dryn {version}{HELP}"));
    }
    let response = response.error_for_status().map_err(wrong)?;
    let mut bytes = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("cannot download {url}: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("cannot download {url}: it is too large"));
    }
    Ok(bytes)
}

/// Downloads and installs a template from the folder `from` of a server.
fn fetch(from: &str, home: &Path, target: Target, key: &[u8]) -> Result<(), String> {
    let client = Client::builder()
        .user_agent(concat!("dryn/", env!("CARGO_PKG_VERSION")))
        // Also where the server sends us to.
        .https_only(from.starts_with("https:"))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| format!("cannot connect: {e}"))?;
    let get = |name: &str, limit| get(&client, &format!("{from}/{name}"), limit);
    let sums = get("SHA256SUMS", MAX_LIST)?;
    let signature = get("SHA256SUMS.sig", MAX_LIST)?;
    let archive = get(&dryn_pack::archive_name(target), MAX_ARCHIVE)?;
    let published = Published {
        sums: &sums,
        signature: &signature,
        archive: &archive,
    };
    dryn_pack::install(home, target, key, published)
        .map_err(|e| format!("the downloaded template was not used: {e}"))
}

/// Puts the template of this version in the folder of Dryn.
pub(crate) fn template(home: &Path, target: Target) -> Result<(), String> {
    let version = env!("CARGO_PKG_VERSION");
    eprintln!(
        "downloading the template of Dryn {version} for {}...",
        target.name()
    );
    fetch(
        &format!("{RELEASES}/v{version}"),
        home,
        target,
        TEMPLATES_KEY,
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    use aws_lc_rs::digest::{SHA256, digest};
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
    use dryn_pack::Template;

    use super::*;

    const TARGET: Target = Target::WindowsX64;

    /// A server with these files until the test ends. Returns its address.
    fn serve(files: Vec<(String, Vec<u8>)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let request = lines.next().unwrap().unwrap();
                while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
                let path = request.split(' ').nth(1).unwrap();
                let file = files.iter().find(|(name, _)| path == format!("/{name}"));
                let (status, body) =
                    file.map_or(("404 Not Found", &[][..]), |(_, b)| ("200 OK", b));
                let size = body.len();
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"
                );
                // The client may leave before the end.
                let _ = stream.write_all(&[head.as_bytes(), body].concat());
            }
        });
        format!("http://{address}")
    }

    #[test]
    fn a_template_is_downloaded_once_it_is_signed() {
        let root = std::env::temp_dir().join(format!("dryn-download-{}", std::process::id()));
        let (author, user) = (root.join("author"), root.join("user"));
        dryn_pack::seal(&dryn_pack::folder(&author, TARGET), TARGET, 1, b"MZ", "MIT").unwrap();
        let (name, archive) = dryn_pack::archive(&author, TARGET).unwrap();
        let mut sums = Vec::new();
        for byte in digest(&SHA256, &archive).as_ref() {
            write!(sums, "{byte:02x}").unwrap();
        }
        writeln!(sums, "  {name}").unwrap();
        let keys = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let key = keys.public_key().as_ref();
        let signature = keys.sign(&sums).as_ref().to_vec();
        let files = |archive: &[u8]| {
            vec![
                ("SHA256SUMS".to_owned(), sums.clone()),
                ("SHA256SUMS.sig".to_owned(), signature.clone()),
                (name.clone(), archive.to_vec()),
            ]
        };

        let nothing = fetch(&serve(Vec::new()), &user, TARGET, key).unwrap_err();
        assert!(nothing.contains("no template is published"), "{nothing}");
        let changed = fetch(&serve(files(b"other")), &user, TARGET, key).unwrap_err();
        assert!(changed.contains("damaged"), "{changed}");
        let good = serve(files(&archive));
        let false_one = fetch(&good, &user, TARGET, TEMPLATES_KEY).unwrap_err();
        assert!(false_one.contains("not signed by Dryn"), "{false_one}");
        assert!(!user.exists());

        fetch(&good, &user, TARGET, key).unwrap();
        let place = dryn_pack::folder(&user, TARGET);
        assert_eq!(Template::load(&place, TARGET, 1).unwrap().executable, b"MZ");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_download_has_a_limit() {
        let address = serve(vec![("x".to_owned(), vec![0; 11])]);
        let client = Client::new();
        let get = |limit| get(&client, &format!("{address}/x"), limit);
        assert_eq!(get(11).unwrap().len(), 11);
        assert!(get(10).unwrap_err().contains("too large"));
    }
}
