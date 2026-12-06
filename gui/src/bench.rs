//! The bench as `lab -j show` and `lab -j status` describe it.

use crate::backend::lab_json;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Deserialize)]
pub struct Port {
    pub port: String,
    pub kind: Option<String>,
    pub dir: Option<String>,
    #[serde(default)]
    pub wired_to: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Component {
    pub name: String,
    #[serde(rename = "type")]
    pub type_id: String,
    pub type_name: Option<String>,
    #[serde(default)]
    pub roles: Vec<String>,
    pub tool: Option<String>,
    pub note: Option<String>,
    pub serial: Option<String>,
    #[serde(default)]
    pub ports: Vec<Port>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Wire {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub temporary: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Status {
    pub state: String,
    pub model: Option<String>,
    pub firmware: Option<String>,
    pub via: Option<String>,
    pub detail: Option<String>,
    pub power_w: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Bench {
    pub path: String,
    pub components: Vec<Component>,
    pub wires: Vec<Wire>,
    pub status: HashMap<String, Status>,
}

/// What a component is for the GUI: an instrument gets a panel and a full card in the drawing;
/// switches and adapters are drawn small, on the wire they serve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Supply,
    Meter,
    Spectrum,
    Vna,
    Switch,
    Adapter,
}

impl Component {
    pub fn kind(&self) -> Kind {
        let has = |r: &str| self.roles.iter().any(|x| x == r);
        if has("supply") {
            Kind::Supply
        } else if has("meter") || has("scope") {
            Kind::Meter
        } else if has("spectrum") {
            Kind::Spectrum
        } else if has("vna") {
            Kind::Vna
        } else if has("mains-switch") {
            Kind::Switch
        } else {
            Kind::Adapter
        }
    }

    pub fn is_instrument(&self) -> bool {
        !matches!(self.kind(), Kind::Switch | Kind::Adapter)
    }

    pub fn title(&self) -> String {
        let t = self.type_name.clone().unwrap_or_else(|| self.type_id.clone());
        t.split(" (").next().unwrap_or(&t).to_string()
    }
}

impl Bench {
    pub fn load() -> Result<Bench, String> {
        let show = lab_json(&["show".into()])?;
        let components: Vec<Component> =
            serde_json::from_value(show["components"].clone()).map_err(|e| format!("lab show: {e}"))?;
        let wires: Vec<Wire> = serde_json::from_value(show["wires"].clone()).map_err(|e| format!("lab show: {e}"))?;
        let mut bench = Bench {
            path: show["bench"].as_str().unwrap_or("").to_string(),
            components,
            wires,
            status: HashMap::new(),
        };
        bench.status = load_status()?;
        Ok(bench)
    }

    pub fn component(&self, name: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.name == name)
    }

    pub fn state(&self, name: &str) -> &str {
        self.status.get(name).map(|s| s.state.as_str()).unwrap_or("unknown")
    }

    pub fn name(&self) -> String {
        std::path::Path::new(&self.path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
    }

    /// The component a port reference belongs to: "psu.out" -> "psu".
    pub fn owner(port: &str) -> &str {
        port.split('.').next().unwrap_or(port)
    }

    /// The port part of a port reference: "bridge1.relay.in" -> "relay.in".
    pub fn port_of(port: &str) -> &str {
        port.split_once('.').map(|p| p.1).unwrap_or("")
    }

    /// The switches and adapters wired to an instrument, as (instrument port, component). They
    /// are drawn and controlled inside that instrument instead of on their own.
    pub fn attached(&self, instrument: &str) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = vec![];
        for w in &self.wires {
            for (mine, other) in [(&w.from, &w.to), (&w.to, &w.from)] {
                let infra = self.component(Bench::owner(other)).filter(|c| !c.is_instrument());
                if let (true, Some(c)) = (Bench::owner(mine) == instrument, infra) {
                    let port = Bench::port_of(mine).to_string();
                    if !out.iter().any(|(_, n)| *n == c.name) {
                        out.push((port, c.name.clone()));
                    }
                }
            }
        }
        out
    }

    /// The instrument a switch or adapter is attached to (see `attached`).
    pub fn host(&self, name: &str) -> Option<String> {
        self.components
            .iter()
            .filter(|c| c.is_instrument())
            .find(|c| self.attached(&c.name).iter().any(|(_, n)| n == name))
            .map(|c| c.name.clone())
    }
}

pub fn load_status() -> Result<HashMap<String, Status>, String> {
    let status = lab_json(&["status".into()])?;
    let mut out = HashMap::new();
    for c in status["components"].as_array().cloned().unwrap_or_default() {
        if let (Some(name), Ok(s)) = (c["name"].as_str(), serde_json::from_value::<Status>(c.clone())) {
            out.insert(name.to_string(), s);
        }
    }
    Ok(out)
}
