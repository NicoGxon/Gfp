use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ActualizacionesConfig {
    pub buscar_al_inicio: bool,
}

impl Default for ActualizacionesConfig {
    fn default() -> Self {
        Self {
            buscar_al_inicio: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ActualizacionesConfig;

    #[test]
    fn valores_por_defecto_habilitan_busqueda_al_inicio() {
        let cfg = ActualizacionesConfig::default();
        assert!(cfg.buscar_al_inicio);
    }

    #[test]
    fn toml_vacio_usa_defecto_y_preserva_desactivacion() {
        let desde_vacio: ActualizacionesConfig = toml::from_str("").unwrap();
        assert_eq!(desde_vacio, ActualizacionesConfig::default());

        let desactivada = ActualizacionesConfig {
            buscar_al_inicio: false,
        };
        let serializada = toml::to_string(&desactivada).unwrap();
        let recargada: ActualizacionesConfig = toml::from_str(&serializada).unwrap();
        assert_eq!(recargada, desactivada);
    }
}
