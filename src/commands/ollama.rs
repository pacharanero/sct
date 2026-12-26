// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Ollama client shared by document and query embedding: checked `/api/embed`
//! requests and best-effort model identity.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::commands::embedding_profile::EmbeddingProfile;

#[derive(Serialize)]
struct EmbedRequest<'a> {
    model: &'a str,
    input: &'a [String],
}

#[derive(Deserialize)]
struct EmbedResponse {
    embeddings: Vec<Vec<f32>>,
}

/// Embed `inputs`, which must already carry the profile's formatting. Returns
/// one finite vector of the profile's dimension per input, in input order, or
/// an error if Ollama's response does not have that shape.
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
        .map_err(|e| {
            anyhow::anyhow!(
                "Could not reach Ollama at {base_url}: {e}\n\
                 Ensure Ollama is running: ollama serve\n\
                 Pull the model if needed: ollama pull {model}"
            )
        })?
        .into_body()
        .read_json()
        .context("parsing Ollama response")?;
    check_embeddings(&response.embeddings, model, profile, inputs.len())?;
    Ok(response.embeddings)
}

/// Check every vector, not only the first: the Arrow writer stores vectors
/// end to end, so one wrong length would shift every later concept's values.
fn check_embeddings(
    embeddings: &[Vec<f32>],
    model: &str,
    profile: EmbeddingProfile,
    expected_count: usize,
) -> Result<()> {
    anyhow::ensure!(
        embeddings.len() == expected_count,
        "Ollama returned {} embeddings for {expected_count} inputs",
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
        anyhow::ensure!(
            embedding.iter().all(|value| value.is_finite()),
            "Ollama returned a non-finite value for input {} of {expected_count}",
            position + 1,
        );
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
    fn embeddings_must_match_the_inputs_and_profile() {
        let model = "nomic-embed-text";
        let profile = embedding_profile::resolve(model).unwrap();
        let good = vec![0.5; profile.expected_dimensions];
        let check = |vectors: &[Vec<f32>]| {
            check_embeddings(vectors, model, profile, 2).map_err(|e| e.to_string())
        };
        assert_eq!(check(&[good.clone(), good.clone()]), Ok(()));

        for vectors in [vec![], vec![good.clone()], vec![good.clone(); 3]] {
            let error = check(&vectors).unwrap_err();
            assert!(error.contains("embeddings for 2 inputs"), "{error}");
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
            assert!(error.contains("non-finite value for input 2"), "{error}");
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
