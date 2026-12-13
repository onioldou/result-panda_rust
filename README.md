# Composition – Résultats de classe (CM1) — version Rust

Réécriture complète de l'application HTML en Rust. Un seul code pour **ordinateur** (Windows, Linux, macOS) et **Android**.

## Contenu
- `core/` : le « cerveau » (testé : 25 tests) — modèle, calculs (total, moyenne, rang, récapitulatif, statistiques, comparaison), sauvegarde compatible avec la version web, import de listes, exports **Excel / Word / PDF**, lecture xlsx/docx/pdf, OCR, **panda 3D** (rendu logiciel, sans carte graphique).
- `app/` : l'interface (Slint) et la logique qui la relie au cœur.

## Lancer sur ordinateur
```
cargo run --release -p compo_app
cargo test -p compo_core          # tests du cœur
```
Premier lancement : installez Rust depuis https://rustup.rs

## Android (non testé ici : pas d'Android SDK dans mon environnement)
```
rustup target add aarch64-linux-android
cargo install cargo-apk        # nécessite Android SDK + NDK (variables ANDROID_HOME, ANDROID_NDK_ROOT)
cargo apk build --release -p compo_app --lib --no-default-features --features ocr
```
Le point d'entrée Android (`android_main`) est dans `app/src/lib.rs`.

## Compatibilité avec la version web
Le bouton « Données → Restaurer » lit les sauvegardes `.json` de l'application HTML, et inversement.

## Limites connues (à connaître honnêtement)
- **Android** : pas de sélecteur de fichiers natif (il demande du code Java/JNI). L'import lit le fichier le plus récent déposé dans le dossier `import/` de l'application ; les exports sont écrits dans `exports/`.
- **OCR (photo)** : fonctionne hors ligne après un téléchargement unique de 2 petits modèles (≈ 12 Mo). Le moteur (`ocrs`) ne lit pas les lettres accentuées : corrigez les accents dans l'écran de vérification avant d'importer. Cette partie n'a pas pu être testée ici (modèles non téléchargeables dans mon environnement) ; seule la compilation est vérifiée.
- **PDF scannés** : seuls les PDF contenant des images JPEG intégrées sont lus par OCR.
- Le guide est une fenêtre pas à pas (sans projecteur sur les éléments).
- Largeur de la colonne « Nom » fixe (150 px).

## Obtenir l'APK sans rien installer (GitHub Actions)
1. Créez un dépôt GitHub gratuit et envoyez-y le contenu de ce dossier.
2. Onglet **Actions → Construire l'APK Android → Run workflow**.
3. Après ~15 à 25 minutes, téléchargez l'artefact **composition-cm1-apk** : c'est le fichier `.apk` à installer sur le téléphone (autorisez « sources inconnues »).
Ce workflow n'a pas pu être exécuté dans mon environnement : si une étape échoue, copiez le message d'erreur et je corrigerai.
