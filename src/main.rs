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

    let ruta_db_cli = std::env::args().nth(1);

    gfp_ui::ejecutar(directorio, ruta_db_cli);
}
