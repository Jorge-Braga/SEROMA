use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Erro de banco de dados: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Erro de serializacao: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Erro de I/O: {0}")]
    Io(#[from] std::io::Error),

    #[error("Erro de audio: {0}")]
    Audio(String),

    #[error("Erro de MIDI: {0}")]
    Midi(String),

    #[error("Entrada invalida: {0}")]
    Validation(String),

    #[error("Pasta protegida ou sem permissao de escrita: {0}")]
    ReadOnlyTarget(String),

    #[error("Erro interno: {0}")]
    Internal(String),
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
