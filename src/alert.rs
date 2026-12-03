use crate::checks::Issue;
use crate::config::Alerts;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

struct State {
    count: u32,
    alerting: bool,
    last_sent: Option<Instant>,
}

pub struct Notifier {
    cfg: Alerts,
    host: String,
    state: HashMap<String, State>,
}

impl Notifier {
    pub fn new(cfg: Alerts, host: String) -> Self {
        Self {
            cfg,
            host,
            state: HashMap::new(),
        }
    }

    /// Display latest issues; sends alerts / recovery notices
    pub fn process(&mut self, issues: &[Issue]) {
        let mut outgoing: Vec<String> = Vec::new();
        let cooldown = Duration::from_secs(self.cfg.cooldown_secs);
        let current: HashSet<&str> = issues.iter().map(|i| i.key.as_str()).collect();

        for i in issues {
            let st = self.state.entry(i.key.clone()).or_insert(State {
                count: 0,
                alerting: false,
                last_sent: None,
            });
            st.count += 1;
            let cooled = st.last_sent.map_or(true, |t| t.elapsed() >= cooldown);
            if st.count >= self.cfg.consecutive && cooled {
                st.alerting = true;
                st.last_sent = Some(Instant::now());
                outgoing.push(format!("🔴 [{}] {}", self.host, i.message));
            }
        }

        let gone: Vec<String> = self
            .state
            .keys()
            .filter(|k| !current.contains(k.as_str()))
            .cloned()
            .collect();
        for key in gone {
            if let Some(st) = self.state.remove(&key) {
                if st.alerting {
                    outgoing.push(format!("✅ [{}] RESOLVED: {}", self.host, key));
                }
            }
        }

        for msg in outgoing {
            println!("ALERT -> {msg}");
            send(&self.cfg, &msg);
        }
    }
}

fn send(cfg: &Alerts, msg: &str) {
    if let Some(url) = &cfg.webhook_url {
        let res = ureq::post(url)
            .timeout(Duration::from_secs(10))
            .send_json(json!({ "text": msg, "content": msg }));
        if let Err(e) = res {
            eprintln!("webhook error: {e}");
        }
    }
    if let (Some(token), Some(chat)) = (&cfg.telegram_bot_token, &cfg.telegram_chat_id) {
        let url = format!("https://api.telegram.org/bot{token}/sendMessage");
        let res = ureq::post(&url)
            .timeout(Duration::from_secs(10))
            .send_json(json!({ "chat_id": chat, "text": msg }));
        if let Err(e) = res {
            eprintln!("telegram error: {e}");
        }
    }
}
