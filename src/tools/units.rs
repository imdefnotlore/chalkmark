pub struct Unit {
    pub name: &'static str,
    factor: f64,
    offset: f64,
}

const fn unit(name: &'static str, factor: f64) -> Unit {
    Unit { name, factor, offset: 0.0 }
}

const fn shifted(name: &'static str, factor: f64, offset: f64) -> Unit {
    Unit { name, factor, offset }
}

pub const UNITS: &[(&str, &[Unit])] = &[
    (
        "Length",
        &[
            unit("mm", 0.001),
            unit("cm", 0.01),
            unit("m", 1.0),
            unit("km", 1000.0),
            unit("inches", 0.0254),
            unit("feet", 0.3048),
            unit("yards", 0.9144),
            unit("miles", 1609.344),
        ],
    ),
    (
        "Mass",
        &[
            unit("mg", 0.000001),
            unit("g", 0.001),
            unit("kg", 1.0),
            unit("tonnes", 1000.0),
            unit("ounces", 0.028349523125),
            unit("pounds", 0.45359237),
        ],
    ),
    ("Temperature", &[shifted("°C", 1.0, 273.15), shifted("°F", 5.0 / 9.0, 459.67), shifted("K", 1.0, 0.0)]),
    (
        "Volume",
        &[
            unit("ml", 0.001),
            unit("litres", 1.0),
            unit("cm³", 0.001),
            unit("m³", 1000.0),
            unit("UK pints", 0.56826125),
            unit("US cups", 0.2365882365),
        ],
    ),
    ("Speed", &[unit("m/s", 1.0), unit("km/h", 1.0 / 3.6), unit("mph", 0.44704)]),
    ("Time", &[unit("seconds", 1.0), unit("minutes", 60.0), unit("hours", 3600.0), unit("days", 86400.0)]),
];

pub fn convert(value: f64, from: &Unit, to: &Unit) -> f64 {
    (value + from.offset) * from.factor / to.factor - to.offset
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(name: &str) -> &'static Unit {
        UNITS.iter().flat_map(|(_, units)| units.iter()).find(|u| u.name == name).unwrap()
    }

    #[test]
    fn converts() {
        for (value, from, to, expected) in [
            (100.0, "°C", "°F", 212.0),
            (-40.0, "°F", "°C", -40.0),
            (36.0, "km/h", "m/s", 10.0),
            (1.0, "miles", "km", 1.609344),
        ] {
            assert!((convert(value, find(from), find(to)) - expected).abs() < 1e-9);
        }
    }
}
