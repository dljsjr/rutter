use std::path::{Path, PathBuf};

use model2vec_rs::model::StaticModel;

#[derive(Debug, thiserror::Error)]
#[error("cannot load Blink-8M from {path}: {source}")]
pub struct LoadError {
    pub path: PathBuf,
    #[source]
    pub source: Box<dyn std::error::Error + Send + Sync>,
}

pub struct Scorer {
    model: StaticModel,
    query_embedding: Vec<f32>,
}

impl Scorer {
    pub fn load(path: &Path, query: &str) -> Result<Self, LoadError> {
        let model =
            StaticModel::from_pretrained(path, None, Some(true), None).map_err(|source| {
                LoadError {
                    path: path.to_owned(),
                    source: source.into_boxed_dyn_error(),
                }
            })?;
        let query_embedding = model.encode_single(query);
        Ok(Self {
            model,
            query_embedding,
        })
    }

    pub fn score(&self, text: &str) -> f64 {
        let score: f32 = self
            .model
            .encode_single(text)
            .iter()
            .zip(&self.query_embedding)
            .map(|(value, query_value)| value * query_value)
            .sum();
        f64::from(score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_model_files_report_the_model_directory() {
        let directory = tempfile::tempdir().unwrap();
        let Err(error) = Scorer::load(directory.path(), "find a decision") else {
            panic!("loaded a model from an empty directory");
        };
        assert_eq!(error.path, directory.path());
    }
}
