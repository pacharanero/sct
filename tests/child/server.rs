// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Run a real `serve` or `gui` child on its own loopback port. Let the child
//! bind port zero so there is no gap between reserving and using the port.

use crate::child::Process;
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::Duration;

pub struct Server {
    process: Process,
    pub base: String,
    pub agent: ureq::Agent,
}

impl Server {
    pub fn start(command: &mut Command) -> Self {
        let mut process = Process(
            command
                .args(["--port", "0"])
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let stderr = process.0.stderr.take().unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        // Keep draining diagnostics until shutdown, even after finding the URL.
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                eprintln!("{line}");
                if let Some(url) = line
                    .strip_prefix("sct serve: FHIR R4 terminology server on ")
                    .or_else(|| line.strip_prefix("sct gui: listening on "))
                    .and_then(|s| s.split_whitespace().next())
                {
                    let _ = send.send(url.to_owned());
                }
            }
        });
        let base = receive
            .recv_timeout(Duration::from_secs(10))
            .expect("server startup URL");
        let port = base
            .strip_prefix("http://127.0.0.1:")
            .and_then(|s| s.split('/').next())
            .and_then(|s| s.parse::<u16>().ok());
        assert!(
            port.is_some_and(|p| p > 0),
            "expected a bound loopback URL: {base}"
        );
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(5)))
            // A method refusal can leave the body unread and close the socket.
            .max_idle_connections_per_host(0)
            .build()
            .into();
        Self {
            process,
            base,
            agent,
        }
    }

    /// GET, or POST a FHIR JSON resource. A successful status alone does not
    /// guarantee that the route performed the intended query.
    pub fn json(&self, path: &str, post: Option<&Value>) -> Value {
        let url = format!("{}{path}", self.base);
        let response = match post {
            Some(body) => self
                .agent
                .post(&url)
                .header("Content-Type", "application/fhir+json")
                .send(body.to_string()),
            None => self.agent.get(&url).call(),
        }
        .unwrap_or_else(|e| panic!("{url}: {e}"));
        let status = response.status();
        let text = response.into_body().read_to_string().unwrap();
        assert_eq!(status, 200, "{url}: {text}");
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{url}: {e}: {text}"))
    }

    pub fn stop(mut self) {
        self.process.0.kill().unwrap();
        self.process.0.wait().unwrap();
    }
}
