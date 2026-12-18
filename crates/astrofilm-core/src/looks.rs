//! "Looks" con nombre: puntos de partida de color en un clic (y para la IA).

use crate::model::Grade;

pub struct Look {
    pub id: &'static str,
    pub name: &'static str,
    pub grade: fn() -> Grade,
}

pub const LOOKS: &[Look] = &[
    Look {
        id: "astro",
        name: "Astro (morado nocturno)",
        grade: astro,
    },
    Look {
        id: "cine",
        name: "Cine (teal & orange)",
        grade: cine,
    },
    Look {
        id: "calido",
        name: "Verano cálido",
        grade: warm,
    },
    Look {
        id: "frio",
        name: "Invierno frío",
        grade: cold,
    },
    Look {
        id: "bn",
        name: "Blanco y negro",
        grade: bw,
    },
    Look {
        id: "vintage",
        name: "Película antigua",
        grade: vintage,
    },
    Look {
        id: "vivo",
        name: "Vivo",
        grade: vivid,
    },
    Look {
        id: "noche",
        name: "Noche americana",
        grade: night,
    },
];

pub fn find(query: &str) -> Option<&'static Look> {
    let q = query.to_lowercase();
    fn alias(s: &str) -> &str {
        match s {
            "teal" | "teal and orange" | "cinematic" | "cinematografico" | "cinematográfico"
            | "película" => "cine",
            "warm" | "cálido" | "verano" => "calido",
            "cold" | "frío" | "invierno" => "frio",
            "blanco y negro" | "b/n" | "bw" | "black and white" | "monocromo" => "bn",
            "retro" | "antiguo" => "vintage",
            "vivid" | "saturado" => "vivo",
            "night" | "day for night" => "noche",
            other => other,
        }
    }
    let key = alias(q.trim());
    LOOKS
        .iter()
        .find(|l| l.id == key || l.name.to_lowercase().contains(key))
}

fn astro() -> Grade {
    Grade {
        contrast: 1.12,
        saturation: 1.1,
        temperature: -0.15,
        tint: 0.35,
        lift: [0.02, 0.0, 0.05],
        gain: [1.03, 0.97, 1.06],
        ..Grade::default()
    }
}
fn cine() -> Grade {
    Grade {
        contrast: 1.15,
        saturation: 0.95,
        lift: [-0.02, 0.01, 0.04],
        gain: [1.06, 1.0, 0.92],
        highlights: -0.1,
        ..Grade::default()
    }
}
fn warm() -> Grade {
    Grade {
        exposure: 0.1,
        temperature: 0.45,
        saturation: 1.12,
        vibrance: 0.2,
        ..Grade::default()
    }
}
fn cold() -> Grade {
    Grade {
        temperature: -0.5,
        saturation: 0.88,
        contrast: 1.05,
        ..Grade::default()
    }
}
fn bw() -> Grade {
    Grade {
        saturation: 0.0,
        contrast: 1.2,
        ..Grade::default()
    }
}
fn vintage() -> Grade {
    Grade {
        contrast: 0.88,
        saturation: 0.75,
        temperature: 0.25,
        lift: [0.06, 0.04, 0.02],
        gain: [0.98, 0.95, 0.86],
        ..Grade::default()
    }
}
fn vivid() -> Grade {
    Grade {
        contrast: 1.1,
        saturation: 1.3,
        vibrance: 0.4,
        ..Grade::default()
    }
}
fn night() -> Grade {
    Grade {
        exposure: -1.2,
        temperature: -0.6,
        saturation: 0.6,
        contrast: 1.15,
        ..Grade::default()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_aliases() {
        assert_eq!(super::find("Teal and orange").unwrap().id, "cine");
        assert_eq!(super::find("blanco y negro").unwrap().id, "bn");
        assert!(super::find("xyz").is_none());
    }
}
