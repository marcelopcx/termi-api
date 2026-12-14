use crate::tipos::{config_dir, Entorno, ParKV, Tema};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigApp {
    pub tema: Tema,
    #[serde(default)]
    pub entorno_activo: usize,
    #[serde(default)]
    pub entornos: Vec<Entorno>,
    #[serde(default = "default_true")]
    pub split_horizontal: bool,
    #[serde(default = "default_true")]
    pub mostrar_sidebar: bool,
}

fn default_true() -> bool {
    true
}

impl Default for ConfigApp {
    fn default() -> Self {
        Self {
            tema: Tema::ApiDark,
            entorno_activo: 0,
            entornos: vec![
                Entorno {
                    nombre: "Desarrollo".into(),
                    variables: vec![
                        ParKV {
                            clave: "base_url".into(),
                            valor: "https://jsonplaceholder.typicode.com".into(),
                            activo: true,
                        },
                        ParKV {
                            clave: "token".into(),
                            valor: "dev_token_demo".into(),
                            activo: true,
                        },
                    ],
                },
                Entorno {
                    nombre: "Producción".into(),
                    variables: vec![
                        ParKV {
                            clave: "base_url".into(),
                            valor: "https://api.ejemplo.com/v1".into(),
                            activo: true,
                        },
                        ParKV {
                            clave: "token".into(),
                            valor: "".into(),
                            activo: true,
                        },
                    ],
                },
            ],
            split_horizontal: true,
            mostrar_sidebar: true,
        }
    }
}

impl ConfigApp {
    pub fn cargar() -> Self {
        let ruta = config_dir().join("config.json");
        if let Ok(txt) = fs::read_to_string(&ruta) {
            if let Ok(mut cfg) = serde_json::from_str::<ConfigApp>(&txt) {
                if cfg.entornos.is_empty() {
                    cfg.entornos = Self::default().entornos;
                }
                if cfg.entorno_activo >= cfg.entornos.len() {
                    cfg.entorno_activo = 0;
                }
                return cfg;
            }
        }
        Self::default()
    }

    pub fn guardar(&self) {
        let dir = config_dir();
        let _ = fs::create_dir_all(&dir);
        let ruta = dir.join("config.json");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(ruta, json);
        }
    }
}

pub fn copiar_al_portapapeles(texto: &str) -> Result<(), String> {
    let programas: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else {
        &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ]
    };

    for (prog, args) in programas {
        if let Ok(mut child) = Command::new(prog)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(texto.as_bytes());
            }
            if child.wait().map(|s| s.success()).unwrap_or(false) {
                return Ok(());
            }
        }
    }
    Err("No se encontró utilidad de portapapeles".into())
}
