# Druckgewinde mit Spiel – SolidCraft-Plugin

![Kalibrier-Teststück: Bolzen und drei Testmuttern](docs/cover.png)

**FDM-Gewinde, die passen.** SolidCrafts Gewinde-Werkzeug kennt kein Gewindespiel: Toleranzklassen wie 6g ändern nur die Beschriftung, nicht die Geometrie. Bolzen und Loch mit gleichem Nennmaß klemmen deshalb im 3D-Druck, und 60°-Flanken hängen steil über.

Dieses Plugin schneidet **modellierte V-Gewinde mit einstellbarem Spiel und 90°-Flanken** (45°-Überhänge, druckt ohne Stützen) – in **vorhandene Bohrungen** und auf vorhandene Wellen und Zapfen.

## Druckgewinde auf Fläche

1. Bohrung oder Welle ganz normal mit **Nennmaß** modellieren (für M10 ein Loch bzw. eine Welle mit Ø 10).
2. *Druckgewinde → Druckgewinde auf Fläche* wählen und die **Bohrungswand** bzw. den **Wellenmantel** anklicken – nahe dem Ende, an dem das Gewinde beginnen soll.
3. Fertig. Das Plugin
   - erkennt, ob es ein Innen- oder Außengewinde ist, und misst den Durchmesser,
   - erzeugt ein Custom-Gewinde (z. B. `Custom 10.4x2.25x90`) mit aktivierter Option *Modelliert*,
   - addiert beim Innengewinde 2 × Spiel auf den Nenndurchmesser (beim Bolzen zieht es 2 × Spiel ab),
   - lässt das Gewinde bei Sacklöchern **bis zum Boden** laufen,
   - setzt **Fasen an beiden freien Enden** (leichtes Ansetzen, gleicht den Elefantenfuß aus),
   - prüft, ob nach Abzug des Spiels noch genug **Flanke trägt**, und warnt oder bricht sonst ab.

| Option | Standard | Bedeutung |
|---|---|---|
| Gewindeart | automatisch | Innen-/Außengewinde; von Hand nur nötig, wenn die Erkennung unsicher ist |
| Normgröße | Aus Fläche | Nenndurchmesser = gemessener Flächendurchmesser, oder M3 … M24 / frei |
| Steigung | 0 = automatisch | 60°: ISO-Regelsteigung; 90°: 1,5-fach (M10 → 2,25 mm), damit das flache Profil genug trägt |
| Flankenwinkel | 90° | 90° druckoptimiert, 60° ISO, oder frei (20–90°) |
| Spiel pro Seite | 0,2 mm | radial; **nur an einem der beiden Teile** eintragen (üblich: Innengewinde), das andere mit 0 |
| Bis zum Boden | an | Sackloch-Gewinde bis zum Bohrungsgrund |
| Fasen an beiden Enden | an | Einführfase an jedem freien Gewindeende |
| Gewindelänge, Gänge, Drehrichtung | ganze Fläche, 1, rechts | erweitert |

![Vorhandenes Sackloch Ø 10 und Durchgangsloch Ø 8 mit Druckgewinde](docs/gewinde-im-loch.png)

## Kalibrier-Teststück erstellen

Das optimale Spiel hängt von Drucker, Düse, Material und Schichthöhe ab. *Kalibrier-Teststück erstellen* erzeugt einen Bolzen (Nennmaß) und drei Testmuttern mit **0,1 / 0,2 / 0,3 mm** Spiel pro Seite (einstellbar). Mutter *n* hat *n* Kerben am Rand; Bolzenkopf und Muttern haben Griffkerben.

Stehend drucken, mit denselben Einstellungen wie das spätere Teil. Die Mutter mit dem kleinsten Spiel, die sich von Hand leicht aufdrehen lässt, gibt den Wert für *Spiel pro Seite*.

## Hinweise

- 90°-Gewinde passen nur zu 90°-Gegenstücken. Für Metallschrauben und -muttern 60° wählen.
- Bolzen und Mutter brauchen dieselbe Steigung und denselben Flankenwinkel.
- Ein Gewinde ändert man über das Gewinde-Feature in der Timeline, nicht durch erneutes Anwenden.
- Gewinde unter Ø 5 mm sind im FDM-Druck kaum belastbar.

## Berechtigungen

Nur SolidCraft-Befehle, kein Datei- oder Netzwerkzugriff:
`model.faces` und `inspect.classify_points` (Fläche vermessen, innen/außen erkennen), `solid.thread` (Gewinde schneiden), `solid.cylinder` (Teststück), `plugin.preview` (schnelle Vorschau), `view.fit` (Ansicht einpassen).

## Bauen

```powershell
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new target/wasm32-unknown-unknown/release/gewindespiel.wasm -o package/gewindespiel/gewindespiel.wasm
python gen_manifest.py
solidcraft-cli plugin check package/gewindespiel
```

Getestet mit SolidCraft 0.58.0. Lizenz: MIT, siehe [LICENSE](LICENSE).
