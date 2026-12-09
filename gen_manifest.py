"""Erzeugt package/gewindespiel/plugin.json (UTF-8, ohne BOM)."""
import json, pathlib

SIZES = [("M3", 0.5), ("M4", 0.7), ("M5", 0.8), ("M6", 1.0), ("M8", 1.25), ("M10", 1.5),
         ("M12", 1.75), ("M16", 2.0), ("M20", 2.5), ("M24", 3.0)]

def size_field(first):
    opts = [first] + [{"const": s, "title": f"{s} (ISO-Steigung {p:g})"} for s, p in SIZES] + \
           [{"const": "custom", "title": "Frei (Durchmesser eingeben)"}]
    return opts

def pitch_field(default):
    return {
        "type": "number", "title": "Steigung", "unit": "mm", "default": default,
        "minimum": 0, "maximum": 50,
        "description": "0 = automatisch: bei 60° die ISO-Regelsteigung, bei 90° die 1,5-fache (z. B. M10 → 2,25 mm), "
                       "damit nach Abzug des Spiels genug Flanke trägt. Beide Gegenstücke brauchen dieselbe Steigung.",
    }

FLANK = {
    "type": "string", "title": "Flankenwinkel", "default": "90",
    "description": "90° hat flache 45°-Überhänge und druckt ohne Stützen sauber, passt aber nur zu 90°-Gegenstücken "
                   "(beide gedruckt). Für Metallschrauben und -muttern 60° (ISO) wählen.",
    "oneOf": [
        {"const": "90", "title": "90° – druckoptimiert (empfohlen)"},
        {"const": "60", "title": "60° – metrisch (ISO)"},
        {"const": "custom", "title": "Frei wählbar"},
    ],
}
FLANK_ANGLE = {
    "type": "number", "title": "Winkel", "unit": "°", "default": 90, "minimum": 20, "maximum": 90,
    "description": "Öffnungswinkel des V-Profils (20–90°).",
    "x-solidcraft-visible-when": {"field": "flank", "eq": "custom"},
}
DIAMETER = {
    "type": "number", "title": "Nenndurchmesser", "unit": "mm", "default": 10, "minimum": 1, "maximum": 300,
    "description": "Außendurchmesser des Gewindes ohne Spiel.",
    "x-solidcraft-visible-when": {"field": "size", "eq": "custom"},
}

thread = {
    "name": "thread",
    "effect": "edit",
    "slots": [{"kind": "ribbon", "name": "Model", "label": "Druckgewinde auf Fläche"}],
    "input_schema": {
        "title": "Druckgewinde auf Fläche",
        "type": "object",
        "x-solidcraft-field-order": "declared",
        "x-solidcraft-sections": "collapsible",
        "required": ["face"],
        "properties": {
            "face": {
                "type": "array", "title": "Zylinderfläche", "minItems": 1, "maxItems": 1,
                "description": "Wellenmantel (Außengewinde/Bolzen) oder Bohrungswand (Innengewinde/Mutter). "
                               "Nahe dem Ende anklicken, an dem das Gewinde beginnen soll.",
                "x-solidcraft-selection": {"version": 1, "accept": ["face"]},
            },
            "kind": {
                "type": "string", "title": "Gewindeart", "default": "auto",
                "oneOf": [
                    {"const": "auto", "title": "Automatisch erkennen"},
                    {"const": "external", "title": "Außengewinde (Bolzen)"},
                    {"const": "internal", "title": "Innengewinde (Mutter/Loch)"},
                ],
            },
            "size": {
                "type": "string", "title": "Normgröße", "default": "auto", "x-solidcraft-section": "Gewinde",
                "description": "„Aus Fläche“: Nenndurchmesser = gemessener Flächendurchmesser. "
                               "Bohrung und Welle also mit Nennmaß modellieren (M10 → Ø 10).",
                "oneOf": size_field({"const": "auto", "title": "Aus Fläche (Durchmesser messen)"}),
            },
            "diameter": DIAMETER,
            "pitch": pitch_field(0),
            "flank": FLANK,
            "flank_angle": FLANK_ANGLE,
            "clearance": {
                "type": "number", "title": "Spiel pro Seite", "unit": "mm", "default": 0.2,
                "minimum": -0.3, "maximum": 1.0, "x-solidcraft-section": "Druckanpassung",
                "description": "Radiales Spiel. Innengewinde: Nenndurchmesser + 2 × Spiel, Bolzen: − 2 × Spiel. "
                               "Nur an EINEM der beiden Teile eintragen (üblich: Innengewinde), das andere mit 0 – sonst addiert es sich. "
                               "Mit dem Kalibrier-Teststück ermitteln. Negativ = Übermaß.",
            },
            "to_bottom": {
                "type": "boolean", "title": "Bis zum Boden (Sackloch)", "default": True,
                "description": "Innengewinde läuft bis zum Boden eines Sacklochs, statt davor zu enden.",
            },
            "chamfer": {
                "type": "boolean", "title": "Fasen an beiden Enden", "default": True,
                "description": "Einführfase an jedem freien Gewindeende: erleichtert das Ansetzen und "
                               "gleicht den Elefantenfuß der ersten Schicht aus.",
            },
            "length": {
                "type": "number", "title": "Gewindelänge", "unit": "mm", "default": 0, "minimum": 0,
                "description": "0 = ganze Fläche.", "x-solidcraft-section": "Erweitert",
            },
            "starts": {
                "type": "integer", "title": "Gänge", "default": 1, "minimum": 1, "maximum": 8,
                "description": "Mehrgängiges Gewinde: Weg je Umdrehung = Gänge × Steigung.",
            },
            "hand": {
                "type": "string", "title": "Drehrichtung", "default": "right",
                "oneOf": [{"const": "right", "title": "Rechtsgewinde"}, {"const": "left", "title": "Linksgewinde"}],
            },
        },
    },
}

calibration = {
    "name": "calibration",
    "effect": "edit",
    "slots": [{"kind": "ribbon", "name": "Model", "label": "Kalibrier-Teststück erstellen"}],
    "input_schema": {
        "title": "Kalibrier-Teststück erstellen",
        "type": "object",
        "x-solidcraft-field-order": "declared",
        "x-solidcraft-sections": "collapsible",
        "properties": {
            "size": {
                "type": "string", "title": "Normgröße", "default": "M10", "x-solidcraft-section": "Gewinde",
                "oneOf": size_field(None)[1:],
            },
            "diameter": DIAMETER,
            "pitch": pitch_field(0),
            "flank": FLANK,
            "flank_angle": FLANK_ANGLE,
            "clearance_1": {"type": "number", "title": "Spiel Mutter 1", "unit": "mm", "default": 0.1,
                            "minimum": -0.3, "maximum": 1.0, "x-solidcraft-section": "Spiel pro Seite",
                            "description": "Mutter 1 bekommt 1 Kerbe am Rand."},
            "clearance_2": {"type": "number", "title": "Spiel Mutter 2", "unit": "mm", "default": 0.2,
                            "minimum": -0.3, "maximum": 1.0, "description": "Mutter 2 bekommt 2 Kerben am Rand."},
            "clearance_3": {"type": "number", "title": "Spiel Mutter 3", "unit": "mm", "default": 0.3,
                            "minimum": -0.3, "maximum": 1.0, "description": "Mutter 3 bekommt 3 Kerben am Rand."},
            "bolt_clearance": {"type": "number", "title": "Spiel Bolzen", "unit": "mm", "default": 0,
                               "minimum": -0.3, "maximum": 1.0,
                               "description": "Verkleinerung des Prüfbolzens pro Seite (0 = Nennmaß, empfohlen)."},
            "bolt_length": {"type": "number", "title": "Bolzenlänge", "unit": "mm", "default": 0,
                            "minimum": 0, "description": "0 = automatisch (Mutterhöhe + 6 Gänge).", "maximum": 300, "x-solidcraft-section": "Lage"},
            "x": {"type": "number", "title": "X", "unit": "mm", "default": 0},
            "y": {"type": "number", "title": "Y", "unit": "mm", "default": 0},
        },
    },
}

manifest = {
    "id": "gewindespiel",
    "name": "Druckgewinde mit Spiel",
    "version": "1.0.0",
    "description": "FDM-Gewinde, die passen: in vorhandene Bohrungen und auf Wellen, 90°-Flanken ohne Stützen, "
                   "einstellbares Spiel pro Seite, Sackloch bis zum Boden, Fasen – plus Kalibrier-Teststück "
                   "zum Ermitteln des Spiels für Drucker und Material.",
    "capabilities": ["commands@0.2"],
    "runtime": {
        "module": "gewindespiel.wasm",
        "commands": ["model.faces", "inspect.classify_points", "solid.cylinder", "solid.thread",
                     "plugin.preview", "view.fit"],
        "entries": [thread, calibration],
        "ribbon_groups": [{"label": "Druckgewinde", "entries": ["thread", "calibration"]}],
        "limits": {"fuel": 2000000000, "memory_mib": 32, "deadline_ms": 20000},
    },
}

out = pathlib.Path(__file__).parent / "package" / "gewindespiel" / "plugin.json"
out.write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8")
print(out)
