fn main() {
    // `tauri.conf.json` lit la version depuis `../package.json`, mais Cargo ne
    // suit pas ce fichier : on le déclare ici pour qu'une montée de version
    // déclenche une recompilation (et donc un titre de fenêtre à jour).
    println!("cargo:rerun-if-changed=../package.json");
    tauri_build::build()
}
