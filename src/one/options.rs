use super::error::{Code, Result};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Options(BTreeMap<String, String>);

impl Options {
    pub fn parse(operation: &str, mut args: impl Iterator<Item = String>) -> Result<Self> {
        let generate = operation == "generate_audio";
        let mut options = Self::default();
        while let Some(key) = args.next() {
            if options.0.contains_key(&key) {
                return Err(Code::InvalidRequest.error(
                    key.as_str(),
                    "Repeated option.",
                    "Supply each option only once.",
                ));
            }
            let value = match key.as_str() {
                "--draft" if generate => String::new(),
                "--model" | "--device" | "--request" if operation != "describe" => {
                    value(&key, &mut args)?
                }
                "--output" if generate => value(&key, &mut args)?,
                _ => {
                    return Err(Code::InvalidRequest.error(
                        key.as_str(),
                        format!("Unexpected argument for {operation}."),
                        "Remove the unexpected argument.",
                    ))
                }
            };
            options.0.insert(key, value);
        }
        if generate && !options.0.contains_key("--draft") {
            return Err(Code::DraftRequired.error(
                "--draft",
                "generate_audio is a draft.",
                "Pass --draft to opt into this call.",
            ));
        }
        Ok(options)
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    pub fn required(&self, name: &str) -> Result<&str> {
        self.get(name).ok_or_else(|| missing(name))
    }
}

fn value(key: &str, args: &mut impl Iterator<Item = String>) -> Result<String> {
    args.next()
        .filter(|s| !s.is_empty() && !s.starts_with("--"))
        .ok_or_else(|| missing(key))
}

fn missing(key: &str) -> super::error::Failure {
    Code::InvalidRequest.error(
        key,
        format!("Missing value for {key}."),
        "Supply the flag followed by a nonempty value.",
    )
}
