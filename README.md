# Simulateur NMEA 2000 — Actisense NGX-1

> 🇫🇷 Ce document est en français — [English version](README.en.md)

Simulateur de réseau NMEA 2000 écrit en Rust, avec interface graphique (egui).
Il permet de configurer les PGN à émettre sur le bus et de les transmettre via une
passerelle **Actisense NGX-1** (également compatible NGT-1), ou en boucle locale
pour tester sans matériel.

![Capture d'écran du simulateur NMEA 2000](assets/screenshot.png)

## Fonctionnalités

- Interface graphique native (egui) pour configurer les PGN.
- **31 PGN** NMEA 2000 prédéfinis avec leurs champs typés : instruments (position,
  cap, vitesse, profondeur, vent, température, pression, moteur, réservoir,
  batterie, heure), **navigation** (route, XTE, distance, DOP), **AIS**
  (positions et données statiques classe A/B) et **informations produit**.
- **Fast-packet** : les PGN de plus de 8 octets (AIS, infos produit, navigation)
  sont automatiquement découpés via le transport ISO (BAM, PGN 60416/60160).
- PGN « personnalisé » : 8 octets bruts + numéro de PGN arbitraire.
- **Températures en °C** : les champs en kelvin sont affichés/saisis en degrés
  Celsius, avec conversion automatique.
- **Variations paramétrables** : chaque champ numérique peut varier dans le temps
  (oscillation, bruit, rampe, marche aléatoire) pour une simulation réaliste.
- Émission périodique (intervalle réglable par PGN) ou coup par coup.
- Réglage par PGN : source, priorité, destination, intervalle, valeurs des champs.
- Journal des trames TX/RX avec identifiant CAN 29 bits et décodage des champs.
- Sauvegarde / rechargement de la configuration (`simu_n2k_config.json`).
- Encodage conforme au standard NMEA 2000 (little-endian, bits réservés à 1),
  vérifié par des tests unitaires (`cargo test`).

## Compilation et lancement

Prérequis : Rust 1.85+ (édition 2024) et, sous Windows, un compilateur C/MSVC
(Visual Studio Build Tools).

```powershell
git clone https://github.com/Soleiado/simu_n2k.git
cd simu_n2k
cargo run --release
```

> La première compilation télécharge et compile les dépendances (eframe/egui) :
> comptez quelques minutes.

## Utilisation avec l'Actisense NGX-1

1. Branchez le NGX-1 (USB-C) et installez son pilote : il apparaît comme port série
   virtuel FTDI (ex. `COM3`).
2. Dans l'application, en haut : mode **Actisense NGX-1 (série)**, sélectionnez le
   port, débit **115200** (ou **230400** si nécessaire), puis **Connecter**.
3. Ajoutez / activez des PGN et cochez **émission périodique** (ou utilisez
   « Envoyer maintenant »).

L'application parle le **protocole binaire Actisense « NGT »** (utilisé par le NGX-1
en *mode Transfer*) :

```
<DLE><STX> <cmd> <len> <data…> <checksum> <DLE><ETX>
```

- `<checksum>` = complément à 2 de la somme `cmd + len + data` (vérification :
  somme totale ≡ 0 mod 256).
- Tout octet `0x10` (DLE) dans le corps est doublé (DLE stuffing).
- Émission : commande `0x94` (N2K_MSG_SEND), payload
  `[prio][PGN 3o][dest][len][data…]`.
- Réception : commande `0x93` (N2K_MSG_RECEIVED), payload
  `[prio][PGN 3o][dest][src][time 4o][len][data…]`, décodé et affiché.

### Remarques matériel

- Le NGX-1 **revient en mode « Convert » à chaque mise sous tension**. À la
  connexion, l'application envoie automatiquement `SetOperatingMode` pour le
  passer en **« Transfer Receive All »** et recevoir/émettre tous les PGN.
- L'adresse source des messages émis est celle de la passerelle (le NGX-1/NGT-1
  impose sa propre adresse ; on ne peut pas usurper une source). Le champ « Source »
  de l'interface sert à l'aperçu de l'identifiant CAN.
- Si aucune trame n'est reçue, vérifiez la terminaison du bus et l'alimentation du
  NGX-1 par le réseau.

## Mode « boucle locale (test) »

Sélectionnez ce mode pour tester l'interface et l'encodage **sans matériel** :
chaque PGN émis est immédiatement renvoyé comme « reçu », ce qui permet de
vérifier le décodage et l'aperçu de trame.

## Configuration des PGN

- **Ajouter** : choisissez un PGN dans la liste (ou « Personnalisé ») puis « Ajouter ».
- Chaque PGN expose ses champs (numériques, listes de choix, octets bruts) et ses
  réglages de transmission.
- L'**aperçu de la trame** montre l'identifiant CAN et les octets de données en
  temps réel.
- **Sauvegarder / Recharger** écrit/lit `simu_n2k_config.json` dans le dossier
  courant.

### Variations (valeurs qui évoluent)

Chaque champ numérique dispose d'un sélecteur « Var » :

| Mode | Effet | Paramètres |
|------|-------|------------|
| — | valeur fixe | — |
| Oscillation | sinusoïde autour de la valeur | amplitude, période (s) |
| Bruit | saut aléatoire autour de la valeur | amplitude, période (pas de temps) |
| Rampe | dent de scie (compteurs, distances) | amplitude, période (durée de rampe) |
| Marche | marche aléatoire bornée | amplitude (pas/bornes), période (intervalle) |

La **valeur de base** reste éditable ; la variation s'y ajoute. Les variations
repartent de zéro à chaque connexion et à chaque activation de l'émission
périodique. Exemples :

- Cap : Oscillation, amplitude 0.03 rad, période 30 s (lacet lent).
- SOG : Bruit, amplitude 0.5 m/s, période 1 s.
- Distance Log : Rampe, amplitude 100 m, période 60 s.
- Niveau de réservoir : Marche, amplitude 1 %, période 5 s (dérive lente).

## PGN pris en charge

| PGN | Nom | Taille |
|-----|-----|--------|
| 60928 | ISO Address Claim (NAME 64 bits) | 8 o |
| 126992 | System Time | 8 o |
| 126996 | Product Information | fast-packet |
| 127250 | Vessel Heading | 8 o |
| 127251 | Rate of Turn | 8 o |
| 127257 | Attitude | 8 o |
| 127258 | Magnetic Variation | 8 o |
| 127488 | Engine Parameters, Rapid Update | 8 o |
| 127489 | Engine Parameters, Dynamic | fast-packet |
| 127505 | Fluid Level | 8 o |
| 127508 | Battery Status | 8 o |
| 128259 | Speed, Water Referenced | 8 o |
| 128267 | Water Depth | 8 o |
| 128275 | Distance Log | fast-packet |
| 129025 | Position, Rapid Update | 8 o |
| 129026 | COG & SOG, Rapid Update | 8 o |
| 129033 | Time & Date | 8 o |
| 129038 | AIS Class A Position Report | fast-packet |
| 129039 | AIS Class B Position Report | fast-packet |
| 129040 | AIS Class B Extended Position Report | fast-packet |
| 129283 | Cross Track Error | 8 o |
| 129284 | Navigation Data | fast-packet |
| 129291 | Set & Drift, Rapid Update | 8 o |
| 129539 | GNSS DOPs | 8 o |
| 129794 | AIS Class A Static & Voyage Data | fast-packet |
| 129809 | AIS Class B Static Data Part A | fast-packet |
| 129810 | AIS Class B Static Data Part B | fast-packet |
| 130306 | Wind Data | 8 o |
| 130312 | Temperature | 8 o |
| 130313 | Humidity | 8 o |
| 130314 | Actual Pressure | 8 o |

Les structures de champs (longueurs, résolutions, tables d'énumération) sont
alignées sur la base de référence open-source **canboat**.

## Limitations actuelles

- Le PGN « personnalisé » est limité à une **trame simple** (8 octets).
- Fast-packet en **broadcast** (BAM) uniquement, jusqu'à 223 octets (pas de
  RTS/CTS adressé).
- Pas de demande d'adresse automatique (claim) ni de gestion d'instance avancée ;
  l'adresse source est réglée manuellement par PGN (et imposée par la passerelle
  pour l'émission réelle).

## Tests

```powershell
cargo test
```

Vérifie l'encodage little-endian (position, cap), le tramage binaire Actisense
(checksum en complément à 2, octet de longueur, DLE stuffing) et l'aller-retour
encodage/décodage.

### Régénérer la capture d'écran

```powershell
$env:SIMU_N2K_SCREENSHOT = "assets/screenshot.png"
cargo run --release
```

L'application capture sa fenêtre au bout de ~1,2 s, écrit le PNG puis quitte.

## Licence

Distribué sous licence [MIT](LICENSE).
