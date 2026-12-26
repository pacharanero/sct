// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Ollama client shared by document and query embedding: checked `/api/embed`
//! requests and best-effort model identity.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::commands::embedding_profile::{checked_l2_norm, EmbeddingProfile};

#[derive(Serialize)]
struct EmbedRequest<'a> {
    model: &'a str,
    input: &'a [String],
}

#[derive(Deserialize)]
struct EmbedResponse {
    embeddings: Vec<Vec<f32>>,
}

/// Embed inputs already formatted for the profile. Ollama supplies the order;
/// we can check the count, dimensions and norms, but cannot detect a permutation.
pub(crate) fn embed(
    base_url: &str,
    model: &str,
    profile: EmbeddingProfile,
    inputs: &[String],
) -> Result<Vec<Vec<f32>>> {
    let url = format!("{}/api/embed", base_url.trim_end_matches('/'));
    let response: EmbedResponse = ureq::post(&url)
        .header("Content-Type", "application/json")
        .send_json(&EmbedRequest {
            model,
            input: inputs,
        })
        .map_err(|error| request_error(error, base_url, model))?
        .into_body()
        .read_json()
        .context("parsing Ollama response")?;
    check_embeddings(&response.embeddings, model, profile, inputs.len())?;
    Ok(response.embeddings)
}

fn request_error(error: ureq::Error, base_url: &str, model: &str) -> anyhow::Error {
    match error {
        ureq::Error::StatusCode(404) => anyhow::anyhow!(
            "Ollama returned HTTP 404 for model {model}. Check --ollama-url and, \
             if the model is missing, run `ollama pull {model}` on the server."
        ),
        ureq::Error::StatusCode(code) => {
            anyhow::anyhow!("Ollama returned HTTP {code} for model {model}")
        }
        ureq::Error::BadUri(_) => anyhow::anyhow!("invalid Ollama URL; check --ollama-url"),
        _ => {
            let endpoint = origin(base_url).unwrap_or_else(|| "the configured endpoint".into());
            anyhow::anyhow!(
                "Could not reach Ollama at {endpoint} for model {model}: {error}\n\
                 Check --ollama-url or start a local server with `ollama serve`."
            )
        }
    }
}

/// Keep URL credentials, paths and query parameters out of diagnostics.
fn origin(base_url: &str) -> Option<String> {
    let uri = base_url.parse::<ureq::http::Uri>().ok()?;
    let scheme = uri.scheme_str()?;
    let host = uri.host()?;
    Some(match uri.port() {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    })
}

/// The Arrow writer stores vectors end to end. A short vector followed by
/// a long one can shift values between concepts without changing the total.
fn check_embeddings(
    embeddings: &[Vec<f32>],
    model: &str,
    profile: EmbeddingProfile,
    expected_count: usize,
) -> Result<()> {
    anyhow::ensure!(
        embeddings.len() == expected_count,
        "Ollama embedding count mismatch: expected {expected_count}, received {}",
        embeddings.len(),
    );
    for (position, embedding) in embeddings.iter().enumerate() {
        anyhow::ensure!(
            embedding.len() == profile.expected_dimensions,
            "model {model} returned {} dimensions for input {} of {expected_count}, \
             but profile {} expects {}; check that the requested Ollama tag is correct",
            embedding.len(),
            position + 1,
            profile.id,
            profile.expected_dimensions,
        );
        checked_l2_norm(embedding).with_context(|| {
            format!(
                "Ollama returned an invalid embedding for input {} of {expected_count}",
                position + 1
            )
        })?;
    }
    Ok(())
}

#[derive(Debug, Default, Serialize)]
pub struct ModelInfo {
    pub version: Option<String>,
    pub resolved_model: Option<String>,
    pub model_digest: Option<String>,
}

pub fn inspect(base_url: &str, requested_model: &str) -> ModelInfo {
    let base_url = base_url.trim_end_matches('/');
    let version = get_json(&format!("{base_url}/api/version"))
        .and_then(|value| value.get("version")?.as_str().map(str::to_string));
    let model = get_json(&format!("{base_url}/api/tags"))
        .and_then(|value| select_model(value.get("models")?.as_array()?, requested_model).cloned());
    ModelInfo {
        version,
        resolved_model: model.as_ref().and_then(|value| {
            value
                .get("name")
                .or_else(|| value.get("model"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        }),
        model_digest: model
            .as_ref()
            .and_then(|value| value.get("digest"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
    }
}

fn get_json(url: &str) -> Option<serde_json::Value> {
    ureq::get(url).call().ok()?.into_body().read_json().ok()
}

fn model_names_match(available: &str, requested: &str) -> bool {
    crate::commands::embedding_profile::compatible_models(available, requested)
}

fn select_model<'a>(
    models: &'a [serde_json::Value],
    requested: &str,
) -> Option<&'a serde_json::Value> {
    models
        .iter()
        .find(|model| {
            model_names(model)
                .into_iter()
                .flatten()
                .any(|name| name == requested)
        })
        .or_else(|| {
            models.iter().find(|model| {
                model_names(model)
                    .into_iter()
                    .flatten()
                    .any(|name| model_names_match(name, requested))
            })
        })
}

fn model_names(model: &serde_json::Value) -> [Option<&str>; 2] {
    [
        model.get("name").and_then(serde_json::Value::as_str),
        model.get("model").and_then(serde_json::Value::as_str),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::embedding_profile;

    #[test]
    fn ollama_diagnostics_name_only_the_origin() {
        let url = "https://user:example@localhost:11434/private?key=example";
        assert_eq!(origin(url).as_deref(), Some("https://localhost:11434"));
        assert_eq!(
            origin("http://[::1]/ollama").as_deref(),
            Some("http://[::1]")
        );
    }

    #[test]
    fn embeddings_must_match_the_inputs_and_profile() {
        let model = "nomic-embed-text";
        let profile = embedding_profile::resolve(model).unwrap();
        let good = vec![0.5; profile.expected_dimensions];
        let check = |vectors: &[Vec<f32>]| {
            check_embeddings(vectors, model, profile, 2).map_err(|e| format!("{e:#}"))
        };
        assert_eq!(check(&[good.clone(), good.clone()]), Ok(()));

        for vectors in [vec![], vec![good.clone()], vec![good.clone(); 3]] {
            let error = check(&vectors).unwrap_err();
            assert!(error.contains("expected 2, received"), "{error}");
        }
        for length in [0, good.len() - 1, good.len() + 1] {
            let error = check(&[good.clone(), vec![0.5; length]]).unwrap_err();
            let expected = format!("returned {length} dimensions for input 2 of 2");
            assert!(error.contains(&expected), "{error}");
        }
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut bad = good.clone();
            *bad.last_mut().unwrap() = value;
            let error = check(&[good.clone(), bad]).unwrap_err();
            assert!(
                error.contains("input 2 of 2: non-finite squared norm"),
                "{error}"
            );
        }
    }

    #[test]
    fn supported_aliases_match_by_embedding_profile() {
        assert!(model_names_match(
            "nomic-embed-text:latest",
            "nomic-embed-text:v1.5"
        ));
        assert!(!model_names_match(
            "nomic-embed-text:v1.5",
            "nomic-embed-text-v2-moe"
        ));
    }

    #[test]
    fn exact_model_tag_wins_over_a_compatible_alias() {
        let models = serde_json::json!([
            {"name": "nomic-embed-text:latest", "digest": "latest"},
            {"name": "nomic-embed-text:v1.5", "digest": "pinned"}
        ]);
        let selected = select_model(models.as_array().unwrap(), "nomic-embed-text:v1.5").unwrap();
        assert_eq!(selected["digest"], "pinned");
    }
}
