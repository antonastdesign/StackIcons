Tous les changements notables apportés au projet Stack Icons, depuis la toute première version jusqu'à la version actuelle, sont documentés dans ce fichier.

[v1.2.3] — 28.12.2026

### Ajouté

- **Navigation au clavier dans les piles :** Déplacez-vous parmi les éléments à l'aide des touches fléchées (`Haut`, `Bas`, `Gauche`, `Droite`) dans les modes **Grille** et **Éventail**, et lancez le raccourci sélectionné avec `Entrée`.
- **Champ de recherche de style WinUI 3 :** La saisie de texte en mode **Grille** affiche désormais une barre de recherche compacte avec un indicateur d'accentuation, une icône de loupe vectorielle et un bouton d'effacement rapide (`×`). Appuyer sur `Échap` efface d'abord la recherche en cours, et un second appui ferme la fenêtre.
- **Prise en charge du français (`Français`) :** Ajout de la traduction complète de l'interface et détection automatique des paramètres régionaux français de Windows (`fr-*`).
- **Serbe (latin) dans l'installateur :** Ajout de la langue **Serbe (latin)** et de son contrat de licence dans l'assistant d'installation Windows.

### Modifié et corrigé

- Correction du retour à la ligne des titres et descriptions longs dans les cartes de paramètres selon la langue choisie.
- Alignement de la largeur et de l'espacement de la mise en page des cartes dans l'éditeur de pile.
- Nettoyage et optimisation générale du code via `cargo clippy`.

[v1.2.2] — 22.12.2026

Ajouté
• Langue d'interface biélorusse (Беларуская) : localisation complète de l'application, avec détection automatique des paramètres régionaux biélorusses de Windows lorsque la langue du système est sélectionnée.
• Menu contextuel système pour les raccourcis en modes Grille et Éventail : un clic droit sur n'importe quel élément d'une pile ouverte affiche désormais le menu contextuel natif de Windows (par exemple, « Exécuter en tant qu'administrateur », « Ouvrir l'emplacement du fichier », « Propriétés », etc.).
• Sauvegarde des raccourcis du bureau (Desktop Backup) : les sauvegardes de tous les raccourcis des piles sont désormais enregistrées automatiquement dans le dossier racine des données (Documents\Stack Icons\Desktop Backup). Une carte « Sauvegarde » a été ajoutée dans la section « Paramètres », permettant d'enregistrer des copies des piles existantes en un seul clic.

Améliorations et corrections
• Mise à jour instantanée des raccourcis sans doublons : lorsqu'une pile est renommée ou supprimée, le raccourci correspondant sur le bureau et dans le dossier de sauvegarde est mis à jour immédiatement, avec une actualisation forcée de l'Explorateur Windows (plus besoin d'appuyer sur F5).
• Apparence modernisée du mode Grille : le pointeur triangulaire (« flèche ») sur le panneau contextuel en mode Grille a été supprimé pour un aspect plus épuré de style WinUI 3.

[v1.2.1] — 21.12.2026

Ajouté

• Vérification des mises à jour de style Windows Update : une carte permettant de rechercher de nouvelles versions a été ajoutée en bas de la section « Paramètres », affichant également la date et l'heure de la dernière vérification. L'application n'accède pas au réseau en arrière-plan ; elle vérifie les mises à jour uniquement lors du clic sur le bouton (via GitVerse pour la langue russe et via GitHub pour toutes les autres langues).
• Couleur d'accentuation automatique de Windows 10/11 : les boutons, interrupteurs, l'indicateur de pile sélectionnée et les accents de l'interface récupèrent désormais automatiquement la couleur d'accentuation du système depuis le registre (HKCU\Software\Microsoft\Windows\DWM\AccentColor), avec un calcul intelligent du contraste du texte pour les thèmes clair et sombre.

Corrigé

• Défilement de la page des paramètres : la carte de vérification des mises à jour a été intégrée dans la zone de défilement principale, garantissant un défilement fluide de toute la page « Paramètres », même lorsque la section « À propos » est développée.

[v1.2.0] — 20.12.2026

Ajouté

• Tri des piles par glisser-déposer : vous pouvez désormais réorganiser les piles en faisant glisser les éléments dans le panneau gauche du gestionnaire de piles ; la barre Dock reflète automatiquement le nouvel ordre.
• Nom de la pile en mode « Grille » : lorsqu'une pile est déployée en vue grille, un en-tête affichant le nom du groupe apparaît en haut de la fenêtre (cette option peut être activée ou désactivée via le paramètre « Afficher le titre de la pile en mode Grille »).
• Libellés sous les icônes dans le Dock horizontal : une option « Afficher les noms sous les icônes (Dock horizontal uniquement) » a été ajoutée, affichant des libellés compacts sur une seule ligne (tronqués par des points de suspension) sous chaque pile et la Corbeille lorsque le Dock est placé en haut ou en bas de l'écran.
• Mise à jour instantanée du titre de la fenêtre lors du changement de langue : le titre système de la fenêtre est traduit immédiatement lorsqu'une nouvelle langue est sélectionnée dans les paramètres.

Amélioré

• Icône nette de la Corbeille Windows 11 et menu contextuel détaché : l'icône système de la Corbeille est désormais extraite en haute résolution (48×48, depuis `imageres.dll`). Le menu contextuel du Dock et de la Corbeille a été déplacé dans une fenêtre WinUI 3 séparée aux coins arrondis ; il n'est plus rogné par la hauteur de la barre Dock et peut être fermé en cliquant n'importe où dans l'espace vide extérieur.

[v1.1.0] — 20.12.2026

Ajouté

• Prise en charge linguistique (russe et anglais) : vous pouvez désormais changer la langue de l'interface en temps réel via « Paramètres → Apparence et comportement » (options incluses : Paramètre système, Русский et English). L'application détecte automatiquement la langue de votre Windows au premier lancement.
• Installateur multilingue : l'installateur basé sur Inno Setup détecte automatiquement la langue de votre Windows et s'exécute en russe ou en anglais.
• Guide de démarrage rapide étape par étape : si aucune pile n'a encore été créée, un guide intuitif en 8 étapes — conçu dans le style WinUI 3 — s'affiche sur l'écran principal.

Amélioré

• Mises à jour transparentes par-dessus les versions précédentes : l'installateur ferme désormais correctement le processus d'arrière-plan du Dock avant de remplacer les fichiers et restaure automatiquement le Dock sur votre bureau une fois l'installation terminée (s'il était actif auparavant).

[v1.0.5] — 19.12.2026

Ajouté

• Intégration de la Corbeille système dans le Dock : vous pouvez désormais ajouter la Corbeille Windows au panneau acrylique du Dock. Elle dispose d'une mise à jour automatique de l'icône (état vide/plein) et d'actions rapides (Ouvrir la Corbeille, Vider la Corbeille).
• Paramètres de position et de marge du Dock : ajout de la possibilité de choisir le bord de l'écran (En bas, En haut, À gauche, À droite) et de définir une marge depuis le bord (0–24 px).
• Mode portable : si un fichier `portable.txt` est présent à côté de l'exécutable `.exe`, la configuration et les icônes personnalisées sont enregistrées dans le dossier du programme.

Corrigé

• Métadonnées de version de l'exécutable : configuration de la génération de ressources via `build.rs` et `winres` afin que le bon numéro de version — plutôt que `0.0.0.0` — s'affiche dans les propriétés du fichier `.exe` dans l'Explorateur Windows.

[v1.0.4] — 18.12.2026

Ajouté

• Mode Dock acrylique flottant : ajout d'une barre de lancement rapide de style « Acrylique » (« Regrouper toutes les piles dans le Dock »), qui rassemble toutes les piles du bureau dans un panneau compact et restaure les raccourcis sur le bureau lorsqu'il est désactivé.
• Conservation de la position des icônes sur le bureau : mémorise et restaure les coordonnées exactes (X, Y) des raccourcis sur le bureau lorsque le Dock est activé ou désactivé.

[v1.0.3] — 17.12.2026

Ajouté

• Sélection d'icônes personnalisées pour les piles : inclut la boîte de dialogue standard de sélection d'icônes Windows (PickIconDlg) et prend en charge les fichiers d'icônes personnalisés `.ico`, `.png`, `.exe` et `.dll` situés dans le dossier « Documents\Stack Icons\Icons ».
• Bouton « Ouvrir le dossier » : ajoute une option permettant d'accéder rapidement au répertoire source de la pile dans l'Explorateur Windows directement depuis le menu déployé.

[v1.0.2] — 16.12.2026

Ajouté

• Recherche instantanée au clavier : lorsqu'une vue « Éventail » ou « Grille » est ouverte, vous pouvez commencer à saisir un nom pour filtrer instantanément les éléments ; appuyez sur Entrée pour lancer la première correspondance, ou sur Retour arrière/Échap pour effacer la recherche et fermer la vue.
• Configuration du nombre de colonnes et mode « Auto » : permet de définir le nombre de colonnes (3–10) pour la vue en grille, avec un basculement automatique entre le mode « Éventail » (jusqu'à 7 éléments) et le mode « Grille » (8 éléments ou plus).

[v1.0.1] — 15.12.2026

Corrigé

• Gestion native 64 bits des raccourcis et des chemins : résolution des problèmes de redirection vers « Program Files (x86) » et correction de l'extraction d'icônes via IShellLinkW sur Windows 10 et Windows 11 64 bits.
• Positionnement multi-écrans et haute densité (High-DPI) : amélioration de la logique garantissant que les menus contextuels restent dans les limites de l'espace de travail de l'écran lors de l'utilisation d'une mise à l'échelle comprise entre 100 % et 200 %.

[v1.0.0] — 14.12.2026

Ajouté
Première version publique : un successeur moderne 64 bits de l'utilitaire « Standalone Stack 2 », écrit en Rust avec une esthétique Windows 11 / WinUI 3. Les fonctionnalités incluent la prise en charge des effets Mica/Acrylique, les thèmes clair et sombre, le déploiement des dossiers en « Éventail » ou en « Grille », ainsi que la possibilité de générer des raccourcis .lnk pour le bureau.