use gfp_config::DirectorioApp;

fn main() {
    let directorio = match DirectorioApp::inicializar() {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!(
                "Error al inicializar el directorio de la aplicación: {}",
                err
            );
            std::process::exit(1);
        }
    };

    let ruta_db = std::env::args()
        .nth(1)
        .unwrap_or_else(|| directorio.db_por_defecto().to_string_lossy().into_owned());

    gfp_ui::ejecutar(directorio, ruta_db);
}
