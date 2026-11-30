//! Widget de notas: cada widget de notas guarda seu texto num arquivo local
//! `%LOCALAPPDATA%\WON\notas\<id>.txt`. Funciona offline e é editado direto no widget (clique
//! duplo) ou pelo editor visual do WON.

use std::path::{Path, PathBuf};

/// Limite do texto de uma nota (caracteres). Mais que isso é cortado ao gravar.
pub const MAX_CHARS: usize = 20_000;

/// Texto mostrado quando a nota está vazia.
pub const EMPTY_HINT: &str = "Clique duas vezes para escrever.";

pub fn dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("WON")
        .join("notas")
}

/// Id de widget aceito como nome de arquivo: letras, números, `-` e `_`.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn file_in(dir: &Path, id: &str) -> Option<PathBuf> {
    valid_id(id).then(|| dir.join(format!("{id}.txt")))
}

pub fn read_in(dir: &Path, id: &str) -> String {
    file_in(dir, id)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

/// Grava a nota de forma atômica (arquivo temporário e troca).
pub fn write_in(dir: &Path, id: &str, text: &str) -> Result<(), String> {
    let p = file_in(dir, id).ok_or("Nome de nota inválido.")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text: String = text.chars().take(MAX_CHARS).collect();
    let tmp = p.with_extension("txt.tmp");
    std::fs::write(&tmp, text.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

pub fn read(id: &str) -> String {
    read_in(&dir(), id)
}

pub fn write(id: &str, text: &str) -> Result<(), String> {
    write_in(&dir(), id, text)
}

/// Texto para desenhar no widget: sem linhas vazias no fim e com a dica quando vazia.
pub fn display(text: &str) -> String {
    let t = text.replace("\r\n", "\n");
    let t = t.trim_end();
    if t.trim().is_empty() {
        EMPTY_HINT.to_string()
    } else {
        t.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_cannot_escape_the_folder() {
        assert!(valid_id("notes1"));
        assert!(valid_id("minha-nota_2"));
        assert!(!valid_id(""));
        assert!(!valid_id("../x"));
        assert!(!valid_id("a\\b"));
        assert!(!valid_id("a b"));
    }

    #[test]
    fn round_trip_and_limit() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(read_in(d.path(), "n1"), "");
        write_in(d.path(), "n1", "comprar café\nligar pro Zé").unwrap();
        assert_eq!(read_in(d.path(), "n1"), "comprar café\nligar pro Zé");
        let big = "x".repeat(MAX_CHARS + 10);
        write_in(d.path(), "n1", &big).unwrap();
        assert_eq!(read_in(d.path(), "n1").chars().count(), MAX_CHARS);
        assert!(write_in(d.path(), "../fora", "x").is_err());
    }

    #[test]
    fn display_shows_hint_when_empty() {
        assert_eq!(display("  \r\n\n"), EMPTY_HINT);
        assert_eq!(display("a\r\nb\n\n"), "a\nb");
    }
}
