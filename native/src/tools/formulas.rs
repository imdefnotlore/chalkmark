pub const FORMULAS: &[(&str, &[(&str, &str)])] = &[
    (
        "Algebra",
        &[
            ("Quadratic formula", "x = (−b ± √(b² − 4ac)) / 2a"),
            ("Difference of squares", "a² − b² = (a − b)(a + b)"),
            ("Straight line", "y = mx + c"),
            ("Gradient", "m = (y₂ − y₁) / (x₂ − x₁)"),
            ("Compound interest", "A = P(1 + r/100)ⁿ"),
        ],
    ),
    (
        "Shape",
        &[
            ("Pythagoras", "a² + b² = c²"),
            ("Circle area", "A = πr²"),
            ("Circumference", "C = 2πr"),
            ("Triangle area", "A = ½bh"),
            ("Trapezium area", "A = ½(a + b)h"),
            ("Cylinder volume", "V = πr²h"),
            ("Sphere volume", "V = ⁴⁄₃πr³"),
        ],
    ),
    (
        "Trigonometry",
        &[
            ("Right triangles", "sin θ = opp/hyp, cos θ = adj/hyp, tan θ = opp/adj"),
            ("Sine rule", "a/sin A = b/sin B = c/sin C"),
            ("Cosine rule", "a² = b² + c² − 2bc cos A"),
            ("Identity", "sin²θ + cos²θ = 1"),
        ],
    ),
    (
        "Physics",
        &[
            ("Speed", "v = d / t"),
            ("Force", "F = ma"),
            ("Density", "ρ = m / V"),
            ("Ohm's law", "V = IR"),
            ("Electrical power", "P = IV"),
            ("Kinetic energy", "E = ½mv²"),
            ("Motion", "v² = u² + 2as"),
        ],
    ),
    ("Chemistry", &[("Moles", "n = m / M"), ("Concentration", "c = n / V"), ("Ideal gas", "pV = nRT")]),
];
