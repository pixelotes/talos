//! The unit tables of `calc.convert`: what the spec lists (docs/spec/basics.md),
//! each with an exact factor to its category's base unit, its everyday names
//! and abbreviations in both languages, and how to write it in a reply.
//!
//! Names and abbreviations are data, not sentences. A unit that is known
//! but not supported (currency, area, data rates, ...) is recognised by
//! [`Resolved`] so the reply can say why.

use talos_core::Lang;
use talos_core::normalise::fold;

use super::rat::Rat;

/// What a unit measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Category {
    Length,
    Mass,
    Temperature,
    Volume,
    Time,
    Data,
    Speed,
    Area,
    Energy,
    Pressure,
    Power,
    Angle,
    Force,
    /// Converted through km/l, not by a factor: l/100 km is its inverse.
    Fuel,
}

impl Category {
    /// The category's name, as vocabulary for the reply.
    pub(crate) fn name(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Category::Length, Lang::Es) => "longitud",
            (Category::Mass, Lang::Es) => "masa",
            (Category::Temperature, Lang::Es) => "temperatura",
            (Category::Volume, Lang::Es) => "volumen",
            (Category::Time, Lang::Es) => "tiempo",
            (Category::Data, Lang::Es) => "tamaño de datos",
            (Category::Speed, Lang::Es) => "velocidad",
            (Category::Area, Lang::Es) => "superficie",
            (Category::Energy, Lang::Es) => "energía",
            (Category::Pressure, Lang::Es) => "presión",
            (Category::Power, Lang::Es) => "potencia",
            (Category::Angle, Lang::Es) => "ángulo",
            (Category::Force, Lang::Es) => "fuerza",
            (Category::Fuel, Lang::Es) => "consumo de combustible",
            (Category::Length, Lang::En) => "length",
            (Category::Mass, Lang::En) => "mass",
            (Category::Temperature, Lang::En) => "temperature",
            (Category::Volume, Lang::En) => "volume",
            (Category::Time, Lang::En) => "time",
            (Category::Data, Lang::En) => "data size",
            (Category::Speed, Lang::En) => "speed",
            (Category::Area, Lang::En) => "area",
            (Category::Energy, Lang::En) => "energy",
            (Category::Pressure, Lang::En) => "pressure",
            (Category::Power, Lang::En) => "power",
            (Category::Angle, Lang::En) => "angle",
            (Category::Force, Lang::En) => "force",
            (Category::Fuel, Lang::En) => "fuel economy",
        }
    }
}

/// One supported unit.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Unit {
    /// The canonical id reported in the `from`/`to` slots.
    pub(crate) id: &'static str,
    pub(crate) category: Category,
    /// Size of one unit in the category's base unit, as `decimal` or
    /// `decimal/decimal` (temperature: unused).
    factor: &'static str,
    /// Written symbol in Spanish and English.
    symbol: [&'static str; 2],
    /// Singular and plural names: Spanish, then English.
    names: [&'static str; 4],
    /// Folded lower-case spellings, singular (a trailing "s"/"es" is also
    /// tried); the plural of a phrase is listed when it needs it.
    aliases: &'static [&'static str],
}

macro_rules! unit {
    ($id:expr, $cat:ident, $factor:expr, [$ses:expr, $sen:expr], [$a:expr, $b:expr, $c:expr, $d:expr], [$($alias:expr),* $(,)?]) => {
        Unit {
            id: $id,
            category: Category::$cat,
            factor: $factor,
            symbol: [$ses, $sen],
            names: [$a, $b, $c, $d],
            aliases: &[$($alias),*],
        }
    };
}

const UNITS: &[Unit] = &[
    // Length, base: metre.
    unit!("mm", Length, "0.001", ["mm", "mm"], ["milímetro", "milímetros", "millimeter", "millimeters"], ["mm", "milimetro", "millimeter", "millimetre"]),
    unit!("cm", Length, "0.01", ["cm", "cm"], ["centímetro", "centímetros", "centimeter", "centimeters"], ["cm", "centimetro", "centimeter", "centimetre"]),
    unit!("m", Length, "1", ["m", "m"], ["metro", "metros", "meter", "meters"], ["m", "metro", "meter", "metre"]),
    unit!("km", Length, "1000", ["km", "km"], ["kilómetro", "kilómetros", "kilometer", "kilometers"], ["km", "kilometro", "kilometer", "kilometre"]),
    unit!("in", Length, "0.0254", ["in", "in"], ["pulgada", "pulgadas", "inch", "inches"], ["in", "inch", "inches", "pulgada"]),
    unit!("ft", Length, "0.3048", ["ft", "ft"], ["pie", "pies", "foot", "feet"], ["ft", "foot", "feet", "pie", "pies"]),
    unit!("yd", Length, "0.9144", ["yd", "yd"], ["yarda", "yardas", "yard", "yards"], ["yd", "yard", "yarda"]),
    unit!("mi", Length, "1609.344", ["mi", "mi"], ["milla", "millas", "mile", "miles"], ["mi", "mile", "milla"]),
    unit!("nmi", Length, "1852", ["mn", "nmi"], ["milla náutica", "millas náuticas", "nautical mile", "nautical miles"], ["nmi", "nautical mile", "milla nautica", "milla marina"]),
    // Mass, base: gram.
    unit!("mg", Mass, "0.001", ["mg", "mg"], ["miligramo", "miligramos", "milligram", "milligrams"], ["mg", "miligramo", "milligram"]),
    unit!("g", Mass, "1", ["g", "g"], ["gramo", "gramos", "gram", "grams"], ["g", "gr", "gramo", "gram", "gramme"]),
    unit!("kg", Mass, "1000", ["kg", "kg"], ["kilogramo", "kilogramos", "kilogram", "kilograms"], ["kg", "kilo", "kilogramo", "kilogram", "kilogramme"]),
    unit!("t", Mass, "1000000", ["t", "t"], ["tonelada métrica", "toneladas métricas", "metric tonne", "metric tonnes"], ["t", "tonne", "metric tonne", "metric ton", "ton", "tonelada", "tonelada metrica"]),
    unit!("oz", Mass, "28.349523125", ["oz", "oz"], ["onza", "onzas", "ounce", "ounces"], ["oz", "ounce", "onza"]),
    unit!("lb", Mass, "453.59237", ["lb", "lb"], ["libra", "libras", "pound", "pounds"], ["lb", "lbs", "pound", "libra"]),
    // Volume, base: millilitre.
    unit!("ml", Volume, "1", ["ml", "ml"], ["mililitro", "mililitros", "milliliter", "milliliters"], ["ml", "mililitro", "milliliter", "millilitre"]),
    unit!("cl", Volume, "10", ["cl", "cl"], ["centilitro", "centilitros", "centiliter", "centiliters"], ["cl", "centilitro", "centiliter", "centilitre"]),
    unit!("l", Volume, "1000", ["l", "L"], ["litro", "litros", "liter", "liters"], ["l", "lt", "litro", "liter", "litre"]),
    unit!("floz", Volume, "29.5735295625", ["fl oz (EE. UU.)", "US fl oz"], ["onza líquida", "onzas líquidas", "fluid ounce", "fluid ounces"], ["fl oz", "floz", "fluid ounce", "onza liquida", "onza fluida"]),
    unit!("gal", Volume, "3785.411784", ["gal (EE. UU.)", "US gal"], ["galón", "galones", "gallon", "gallons"], ["gal", "galon", "gallon"]),
    // Time, base: second. Years and months are calendar averages.
    unit!("s", Time, "1", ["s", "s"], ["segundo", "segundos", "second", "seconds"], ["s", "sec", "secs", "seg", "segundo", "second"]),
    unit!("min", Time, "60", ["min", "min"], ["minuto", "minutos", "minute", "minutes"], ["min", "mins", "minuto", "minute"]),
    unit!("h", Time, "3600", ["h", "h"], ["hora", "horas", "hour", "hours"], ["h", "hr", "hrs", "hora", "hour"]),
    unit!("day", Time, "86400", ["día", "day"], ["día", "días", "day", "days"], ["day", "dia"]),
    unit!("week", Time, "604800", ["semana", "week"], ["semana", "semanas", "week", "weeks"], ["week", "semana", "wk"]),
    unit!("month", Time, "2629746", ["mes", "month"], ["mes", "meses", "month", "months"], ["month", "mes", "meses"]),
    unit!("year", Time, "31556952", ["año", "year"], ["año", "años", "year", "years"], ["year", "yr", "yrs", "ano"]),
    // Data size, base: byte. Decimal prefixes by default, binary on request.
    unit!("bit", Data, "0.125", ["bit", "bit"], ["bit", "bits", "bit", "bits"], ["bit"]),
    unit!("B", Data, "1", ["B", "B"], ["byte", "bytes", "byte", "bytes"], ["byte", "octeto"]),
    unit!("kB", Data, "1000", ["kB", "kB"], ["kilobyte", "kilobytes", "kilobyte", "kilobytes"], ["kb", "kilobyte"]),
    unit!("MB", Data, "1000000", ["MB", "MB"], ["megabyte", "megabytes", "megabyte", "megabytes"], ["mb", "megabyte", "mega"]),
    unit!("GB", Data, "1000000000", ["GB", "GB"], ["gigabyte", "gigabytes", "gigabyte", "gigabytes"], ["gb", "gigabyte", "giga"]),
    unit!("TB", Data, "1000000000000", ["TB", "TB"], ["terabyte", "terabytes", "terabyte", "terabytes"], ["tb", "terabyte", "tera"]),
    unit!("KiB", Data, "1024", ["KiB", "KiB"], ["kibibyte", "kibibytes", "kibibyte", "kibibytes"], ["kib", "kibibyte"]),
    unit!("MiB", Data, "1048576", ["MiB", "MiB"], ["mebibyte", "mebibytes", "mebibyte", "mebibytes"], ["mib", "mebibyte"]),
    unit!("GiB", Data, "1073741824", ["GiB", "GiB"], ["gibibyte", "gibibytes", "gibibyte", "gibibytes"], ["gib", "gibibyte"]),
    unit!("TiB", Data, "1099511627776", ["TiB", "TiB"], ["tebibyte", "tebibytes", "tebibyte", "tebibytes"], ["tib", "tebibyte"]),
    unit!("Kb", Data, "125", ["Kb", "Kb"], ["kilobit", "kilobits", "kilobit", "kilobits"], ["kbit", "kilobit"]),
    unit!("Mb", Data, "125000", ["Mb", "Mb"], ["megabit", "megabits", "megabit", "megabits"], ["mbit", "megabit"]),
    unit!("Gb", Data, "125000000", ["Gb", "Gb"], ["gigabit", "gigabits", "gigabit", "gigabits"], ["gbit", "gigabit"]),
    unit!("Tb", Data, "125000000000", ["Tb", "Tb"], ["terabit", "terabits", "terabit", "terabits"], ["tbit", "terabit"]),
    // Speed, base: metre per second.
    unit!("m/s", Speed, "1", ["m/s", "m/s"], ["metro por segundo", "metros por segundo", "metre per second", "metres per second"], ["m/s", "mps", "metro por segundo", "metros por segundo", "meter per second", "meters per second", "metre per second", "metres per second"]),
    unit!("km/h", Speed, "5/18", ["km/h", "km/h"], ["kilómetro por hora", "kilómetros por hora", "kilometre per hour", "kilometres per hour"], ["km/h", "kmh", "kph", "km/hr", "kilometro por hora", "kilometros por hora", "kilometer per hour", "kilometers per hour", "kilometre per hour", "kilometres per hour"]),
    unit!("mph", Speed, "0.44704", ["mph", "mph"], ["milla por hora", "millas por hora", "mile per hour", "miles per hour"], ["mph", "mi/h", "milla por hora", "millas por hora", "mile per hour", "miles per hour"]),
    unit!("kn", Speed, "463/900", ["nudo", "kn"], ["nudo", "nudos", "knot", "knots"], ["kn", "kt", "kts", "knot", "nudo"]),
    // Kitchen volumes: the US cup, pint and quart; metric spoons.
    unit!("cup", Volume, "236.5882365", ["taza (EE. UU.)", "US cup"], ["taza (EE. UU.)", "tazas (EE. UU.)", "US cup", "US cups"], ["taza", "cup"]),
    unit!("tbsp", Volume, "15", ["cda", "tbsp"], ["cucharada", "cucharadas", "tablespoon", "tablespoons"], ["cucharada", "cda", "tablespoon", "tbsp", "tbs", "cucharada sopera"]),
    unit!("tsp", Volume, "5", ["cdta", "tsp"], ["cucharadita", "cucharaditas", "teaspoon", "teaspoons"], ["cucharadita", "cdta", "teaspoon", "tsp", "cucharada de cafe", "cucharada de postre"]),
    unit!("pt", Volume, "473.176473", ["pinta (EE. UU.)", "US pt"], ["pinta (EE. UU.)", "pintas (EE. UU.)", "US pint", "US pints"], ["pinta", "pint", "pt"]),
    unit!("qt", Volume, "946.352946", ["cuarto de galón (EE. UU.)", "US qt"], ["cuarto de galón (EE. UU.)", "cuartos de galón (EE. UU.)", "US quart", "US quarts"], ["quart", "qt", "cuarto de galon"]),
    // Area, base: square metre.
    unit!("cm²", Area, "0.0001", ["cm²", "cm²"], ["centímetro cuadrado", "centímetros cuadrados", "square centimetre", "square centimetres"], ["cm2", "cm²", "centimetro cuadrado", "square centimeter", "square centimetre", "sq cm"]),
    unit!("m²", Area, "1", ["m²", "m²"], ["metro cuadrado", "metros cuadrados", "square metre", "square metres"], ["m2", "m²", "metro cuadrado", "square meter", "square metre", "sq m"]),
    unit!("km²", Area, "1000000", ["km²", "km²"], ["kilómetro cuadrado", "kilómetros cuadrados", "square kilometre", "square kilometres"], ["km2", "km²", "kilometro cuadrado", "square kilometer", "square kilometre", "sq km"]),
    unit!("ha", Area, "10000", ["ha", "ha"], ["hectárea", "hectáreas", "hectare", "hectares"], ["ha", "hectarea", "hectare"]),
    unit!("in²", Area, "0.00064516", ["in²", "in²"], ["pulgada cuadrada", "pulgadas cuadradas", "square inch", "square inches"], ["in2", "in²", "sq in", "square inch", "square inches", "pulgada cuadrada"]),
    unit!("ft²", Area, "0.09290304", ["ft²", "ft²"], ["pie cuadrado", "pies cuadrados", "square foot", "square feet"], ["ft2", "ft²", "sq ft", "square foot", "square feet", "pie cuadrado"]),
    unit!("yd²", Area, "0.83612736", ["yd²", "yd²"], ["yarda cuadrada", "yardas cuadradas", "square yard", "square yards"], ["yd2", "yd²", "sq yd", "square yard", "yarda cuadrada"]),
    unit!("acre", Area, "4046.8564224", ["acre", "acre"], ["acre", "acres", "acre", "acres"], ["acre"]),
    unit!("mi²", Area, "2589988.110336", ["mi²", "mi²"], ["milla cuadrada", "millas cuadradas", "square mile", "square miles"], ["mi2", "mi²", "sq mi", "square mile", "milla cuadrada"]),
    // Energy, base: joule. The calorie is the thermochemical one; a food
    // "Calorie" is a kilocalorie.
    unit!("J", Energy, "1", ["J", "J"], ["julio", "julios", "joule", "joules"], ["j", "julio", "joule"]),
    unit!("kJ", Energy, "1000", ["kJ", "kJ"], ["kilojulio", "kilojulios", "kilojoule", "kilojoules"], ["kj", "kilojulio", "kilojoule"]),
    unit!("MJ", Energy, "1000000", ["MJ", "MJ"], ["megajulio", "megajulios", "megajoule", "megajoules"], ["megajulio", "megajoule"]),
    unit!("cal", Energy, "4.184", ["cal", "cal"], ["caloría", "calorías", "calorie", "calories"], ["cal", "caloria", "calorie"]),
    unit!("kcal", Energy, "4184", ["kcal", "kcal"], ["kilocaloría", "kilocalorías", "kilocalorie", "kilocalories"], ["kcal", "kilocaloria", "kilocalorie"]),
    unit!("Wh", Energy, "3600", ["Wh", "Wh"], ["vatio hora", "vatios hora", "watt-hour", "watt-hours"], ["wh", "vatio hora", "watt hour", "watt-hour"]),
    unit!("kWh", Energy, "3600000", ["kWh", "kWh"], ["kilovatio hora", "kilovatios hora", "kilowatt-hour", "kilowatt-hours"], ["kwh", "kilovatio hora", "kilowatt hour", "kilowatt-hour"]),
    unit!("BTU", Energy, "1055.05585262", ["BTU", "BTU"], ["BTU", "BTU", "BTU", "BTU"], ["btu"]),
    // Pressure, base: pascal.
    unit!("Pa", Pressure, "1", ["Pa", "Pa"], ["pascal", "pascales", "pascal", "pascals"], ["pa", "pascal", "pascale"]),
    unit!("hPa", Pressure, "100", ["hPa", "hPa"], ["hectopascal", "hectopascales", "hectopascal", "hectopascals"], ["hpa", "hectopascal", "hectopascale"]),
    unit!("kPa", Pressure, "1000", ["kPa", "kPa"], ["kilopascal", "kilopascales", "kilopascal", "kilopascals"], ["kpa", "kilopascal", "kilopascale"]),
    unit!("MPa", Pressure, "1000000", ["MPa", "MPa"], ["megapascal", "megapascales", "megapascal", "megapascals"], ["mpa", "megapascal", "megapascale"]),
    unit!("bar", Pressure, "100000", ["bar", "bar"], ["bar", "bares", "bar", "bar"], ["bar", "bare"]),
    unit!("mbar", Pressure, "100", ["mbar", "mbar"], ["milibar", "milibares", "millibar", "millibars"], ["mbar", "milibar", "millibar", "milibare"]),
    unit!("atm", Pressure, "101325", ["atm", "atm"], ["atmósfera", "atmósferas", "atmosphere", "atmospheres"], ["atm", "atmosfera", "atmosphere"]),
    unit!("psi", Pressure, "6894.757293168", ["psi", "psi"], ["libra por pulgada cuadrada", "libras por pulgada cuadrada", "pound per square inch", "pounds per square inch"], ["psi", "libra por pulgada cuadrada", "pound per square inch"]),
    unit!("mmHg", Pressure, "133.322387415", ["mmHg", "mmHg"], ["milímetro de mercurio", "milímetros de mercurio", "millimetre of mercury", "millimetres of mercury"], ["mmhg", "milimetro de mercurio", "millimeter of mercury", "millimetre of mercury"]),
    // Power, base: watt.
    unit!("W", Power, "1", ["W", "W"], ["vatio", "vatios", "watt", "watts"], ["w", "vatio", "watt"]),
    unit!("kW", Power, "1000", ["kW", "kW"], ["kilovatio", "kilovatios", "kilowatt", "kilowatts"], ["kw", "kilovatio", "kilowatt"]),
    unit!("MW", Power, "1000000", ["MW", "MW"], ["megavatio", "megavatios", "megawatt", "megawatts"], ["megavatio", "megawatt"]),
    unit!("hp", Power, "745.69987158227022", ["hp", "hp"], ["caballo de potencia", "caballos de potencia", "horsepower", "horsepower"], ["hp", "horsepower", "caballo de potencia", "caballo de fuerza"]),
    unit!("CV", Power, "735.49875", ["CV", "CV"], ["caballo de vapor", "caballos de vapor", "metric horsepower", "metric horsepower"], ["cv", "caballo de vapor", "caballo", "metric horsepower", "ps"]),
    // Angle, base: degree. A radian is irrational in degrees: its factor
    // is rounded, and its results shown as approximate.
    unit!("°", Angle, "1", ["°", "°"], ["grado", "grados", "degree", "degrees"], ["grado sexagesimal", "degree of arc"]),
    unit!("rad", Angle, "57.29577951308232", ["rad", "rad"], ["radián", "radianes", "radian", "radians"], ["rad", "radian", "radiane"]),
    unit!("gon", Angle, "0.9", ["gon", "gon"], ["gradián", "gradianes", "gradian", "gradians"], ["gon", "grad", "gradian", "gradiane", "grado centesimal"]),
    unit!("arcmin", Angle, "1/60", ["′", "′"], ["minuto de arco", "minutos de arco", "arcminute", "arcminutes"], ["arcmin", "minuto de arco", "arcminute", "minute of arc"]),
    unit!("arcsec", Angle, "1/3600", ["″", "″"], ["segundo de arco", "segundos de arco", "arcsecond", "arcseconds"], ["arcsec", "segundo de arco", "arcsecond", "second of arc"]),
    unit!("turn", Angle, "360", ["vuelta", "turn"], ["vuelta", "vueltas", "turn", "turns"], ["vuelta", "turn", "revolucion", "revolution"]),
    // Force, base: newton. A kilogram or pound beside a force is read as
    // its force (`force_twin`).
    unit!("N", Force, "1", ["N", "N"], ["newton", "newtons", "newton", "newtons"], ["n", "newton"]),
    unit!("kN", Force, "1000", ["kN", "kN"], ["kilonewton", "kilonewtons", "kilonewton", "kilonewtons"], ["kilonewton"]),
    unit!("dyn", Force, "1/100000", ["dyn", "dyn"], ["dina", "dinas", "dyne", "dynes"], ["dyn", "dina", "dyne"]),
    unit!("kgf", Force, "9.80665", ["kgf", "kgf"], ["kilogramo-fuerza", "kilogramos-fuerza", "kilogram-force", "kilograms-force"], ["kgf", "kp", "kilopondio", "kilopond", "kilogramo fuerza", "kilogramo-fuerza", "kilogram force", "kilogram-force"]),
    unit!("lbf", Force, "4.4482216152605", ["lbf", "lbf"], ["libra-fuerza", "libras-fuerza", "pound-force", "pounds-force"], ["lbf", "libra fuerza", "libra-fuerza", "pound force", "pound-force"]),
    // Fuel economy: factors to km/l, for the two direct units; l/100 km is
    // the inverse (`convert_fuel`).
    unit!("km/l", Fuel, "1", ["km/l", "km/l"], ["kilómetro por litro", "kilómetros por litro", "kilometre per litre", "kilometres per litre"], ["km/l", "kml", "kpl", "kilometro por litro", "kilometer per liter", "kilometre per litre"]),
    unit!("mpg", Fuel, "1609.344/3785.411784", ["mpg (EE. UU.)", "US mpg"], ["milla por galón", "millas por galón", "mile per gallon", "miles per gallon"], ["mpg", "milla por galon", "mile per gallon", "miles per gallon"]),
    unit!("l/100km", Fuel, "1", ["l/100 km", "l/100 km"], ["litro cada 100 km", "litros cada 100 km", "litre per 100 km", "litres per 100 km"], ["l/100km", "l/100 km", "litros/100km", "litros/100 km", "litro cada 100 km", "litros cada 100 km", "liter per 100 km", "litre per 100 km", "liters per 100 km", "litres per 100 km"]),
];

/// Temperature scales: id, symbol, names, aliases.
const TEMPERATURES: &[Unit] = &[
    unit!("°C", Temperature, "1", ["°C", "°C"], ["grado Celsius", "grados Celsius", "degree Celsius", "degrees Celsius"], ["c", "°c", "oc", "celsius", "centigrado", "grado celsius", "grados celsius", "grados centigrados", "degree celsius", "degrees celsius", "deg c", "degrees c", "grados c", "ºc"]),
    unit!("°F", Temperature, "1", ["°F", "°F"], ["grado Fahrenheit", "grados Fahrenheit", "degree Fahrenheit", "degrees Fahrenheit"], ["f", "°f", "of", "fahrenheit", "grado fahrenheit", "grados fahrenheit", "degree fahrenheit", "degrees fahrenheit", "deg f", "degrees f", "grados f", "ºf"]),
    unit!("K", Temperature, "1", ["K", "K"], ["kelvin", "kelvin", "kelvin", "kelvin"], ["k", "°k", "kelvin", "grado kelvin", "grados kelvin", "degrees kelvin", "degrees k"]),
];

/// Bare "degrees": the scale is the one that is not the target.
const BARE_DEGREES: &[&str] = &["grado", "grados", "degree", "degrees", "deg", "°", "o"];

/// What a unit's text turned out to be.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Resolved {
    Unit(&'static Unit),
    /// "grados" / "degrees" with no scale.
    BareDegrees,
    Currency,
    Area,
    DataRate,
    /// Pressure, energy, power and the like: a unit, but not a supported
    /// category.
    OtherCategory,
    Unknown,
}

impl Unit {
    pub(crate) fn is_bit_based(&self) -> bool {
        matches!(self.id, "bit" | "Kb" | "Mb" | "Gb" | "Tb")
    }

    /// The unit as written in a reply for `amount_is_one`: symbols, except
    /// time units, which are named. `named` adds the name of a data unit in
    /// brackets, where "Mb" and "MB" must not be confused.
    pub(crate) fn display(&self, lang: Lang, plural: bool, named: bool) -> String {
        let i = usize::from(lang == Lang::En);
        // Time units and those with no short symbol are named.
        if self.category == Category::Time || matches!(self.id, "cup" | "pt" | "qt" | "acre" | "turn" | "°" | "arcmin" | "arcsec" | "kn") {
            return self.name(lang, plural).to_owned();
        }
        if named && self.category == Category::Data {
            return format!("{} ({})", self.symbol[i], self.name(lang, true));
        }
        self.symbol[i].to_owned()
    }

    /// The unit's name, singular or plural.
    pub(crate) fn name(&self, lang: Lang, plural: bool) -> &'static str {
        let base = if lang == Lang::En { 2 } else { 0 };
        self.names[base + usize::from(plural)]
    }

    /// Size of one unit in the category's base unit.
    pub(crate) fn factor(&self) -> Rat {
        let parse = |text: &str| -> Rat {
            match text.split_once('.') {
                Some((int, frac)) => Rat::from_decimal(
                    false,
                    &format!("{int}{frac}"),
                    -i64::try_from(frac.len()).unwrap_or(0),
                ),
                None => Rat::from_decimal(false, text, 0),
            }
            .unwrap_or_else(|_| Rat::from_int(1))
        };
        match self.factor.split_once('/') {
            Some((n, d)) => parse(n).div(&parse(d)).unwrap_or_else(|_| Rat::from_int(1)),
            None => parse(self.factor),
        }
    }
}

/// Looks a unit up by what the user wrote (original spelling: the case of
/// "Mb" against "MB" matters for data sizes).
pub(crate) fn resolve(raw: &str) -> Resolved {
    let trimmed = raw.trim().trim_end_matches(['.', ',', '?', '!']).trim();
    // Capital K/M/G/T with a lower-case b: bits. A capital B: bytes.
    match trimmed {
        "Kb" | "Mb" | "Gb" | "Tb" => return by_id(trimmed),
        // "kN" is a kilonewton; "kn", a knot.
        "kN" => return by_id("kN"),
        "B" => return by_id("B"),
        _ => {}
    }
    let key = clean(trimmed);
    if key.is_empty() {
        return Resolved::Unknown;
    }
    if BARE_DEGREES.contains(&key.as_str()) {
        return Resolved::BareDegrees;
    }
    let candidates = singulars(&key);
    for candidate in &candidates {
        if let Some(unit) = UNITS
            .iter()
            .chain(TEMPERATURES)
            .find(|u| u.aliases.contains(&candidate.as_str()))
        {
            return Resolved::Unit(unit);
        }
    }
    unsupported(&key)
}

fn by_id(id: &str) -> Resolved {
    UNITS
        .iter()
        .find(|u| u.id == id)
        .map_or(Resolved::Unknown, Resolved::Unit)
}

/// Lower case, no accents, "us"/"u.s." dropped, spaces collapsed, dots
/// removed ("fl. oz" is "fl oz").
fn clean(text: &str) -> String {
    let folded = fold(&text.to_lowercase());
    let folded = folded.replace('.', "");
    folded
        .split_whitespace()
        .filter(|w| !matches!(*w, "us" | "eeuu" | "estadounidense" | "estadounidenses"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The key, then without a plural ending.
fn singulars(key: &str) -> Vec<String> {
    let mut out = vec![key.to_owned()];
    if key.len() > 3 {
        for ending in ["s", "es"] {
            if let Some(stem) = key.strip_suffix(ending) {
                out.push(stem.to_owned());
            }
        }
    }
    // "millas nauticas": each word without its plural "s".
    let per_word: Vec<&str> = key
        .split(' ')
        .map(|w| if w.len() > 3 { w.strip_suffix('s').unwrap_or(w) } else { w })
        .collect();
    out.push(per_word.join(" "));
    out
}

/// Units the calculator knows it does not convert, to say so plainly.
fn unsupported(key: &str) -> Resolved {
    const CURRENCY: &[&str] = &[
        "euro", "eur", "€", "dolar", "dollar", "usd", "$", "libra esterlina", "pound sterling",
        "gbp", "£", "yen", "jpy", "peso", "bitcoin", "btc", "franco", "chf",
    ];
    const AREA: &[&str] = &["are", "area"];
    const OTHER: &[&str] = &["hertz", "hz", "lumen", "lux", "decibel", "db"];
    let words: Vec<&str> = key.split(' ').collect();
    let singular = |k: &str| singulars(k);
    if singular(key).iter().any(|k| CURRENCY.contains(&k.as_str())) {
        return Resolved::Currency;
    }
    let squared = key
        .strip_suffix('2')
        .is_some_and(|stem| stem.chars().all(|c| c.is_ascii_alphabetic()) && !stem.is_empty());
    if squared
        || words.first().is_some_and(|w| matches!(*w, "sq" | "square"))
        || key.contains("cuadrad")
        || singular(key).iter().any(|k| AREA.contains(&k.as_str()))
    {
        return Resolved::Area;
    }
    let rate = key.contains("bps")
        || key.contains("bit/s")
        || key.contains("per second") && key.contains("bit")
        || (key.ends_with("/s")
            && key.contains('b')
            && key.starts_with(['k', 'm', 'g', 't']));
    if rate {
        return Resolved::DataRate;
    }
    if singular(key).iter().any(|k| OTHER.contains(&k.as_str())) {
        return Resolved::OtherCategory;
    }
    Resolved::Unknown
}

/// `amount` of `from` in `to`, both fuel economies: through km/l, l/100 km
/// being its inverse. `None` for a zero consumption or distance.
pub(crate) fn convert_fuel(amount: &Rat, from: &Unit, to: &Unit) -> Option<Rat> {
    let hundred = Rat::from_int(100);
    let km_per_l = if from.id == "l/100km" {
        if amount.is_zero() {
            return None;
        }
        hundred.div(amount).ok()?
    } else {
        amount.mul(&from.factor()).ok()?
    };
    let out = if to.id == "l/100km" {
        if km_per_l.is_zero() {
            return None;
        }
        hundred.div(&km_per_l).ok()?
    } else {
        km_per_l.div(&to.factor()).ok()?
    };
    out.within_limit().ok()
}

/// The force a mass unit stands for beside a force ("10 newton a kg" is
/// kilograms-force): kg → kgf, lb → lbf.
pub(crate) fn force_twin(mass: &Unit) -> Option<&'static Unit> {
    let id = match mass.id {
        "kg" => "kgf",
        "lb" => "lbf",
        _ => return None,
    };
    UNITS.iter().find(|u| u.id == id)
}

/// The angle degree, for a bare "grados" beside an angle unit.
pub(crate) fn angle_degree() -> &'static Unit {
    UNITS.iter().find(|u| u.id == "°").unwrap_or(&UNITS[0])
}

/// `amount` of `from` in `to`, both of one category (not temperature).
pub(crate) fn convert_linear(amount: &Rat, from: &Unit, to: &Unit) -> Option<Rat> {
    amount
        .mul(&from.factor())
        .ok()?
        .div(&to.factor())
        .ok()?
        .within_limit()
        .ok()
}

/// A temperature in `from`, in Kelvin.
fn to_kelvin(amount: &Rat, from: &Unit) -> Option<Rat> {
    let ratio = |n: i64, d: i64| Rat::from_int(n).div(&Rat::from_int(d)).ok();
    let kelvin_offset = Rat::from_decimal(false, "27315", -2).ok()?;
    match from.id {
        "°C" => amount.add(&kelvin_offset).ok(),
        "°F" => amount
            .sub(&Rat::from_int(32))
            .ok()?
            .mul(&ratio(5, 9)?)
            .ok()?
            .add(&kelvin_offset)
            .ok(),
        _ => Some(amount.clone()),
    }
}

/// A temperature in Kelvin, in `to`.
fn from_kelvin(kelvin: &Rat, to: &Unit) -> Option<Rat> {
    let ratio = |n: i64, d: i64| Rat::from_int(n).div(&Rat::from_int(d)).ok();
    let kelvin_offset = Rat::from_decimal(false, "27315", -2).ok()?;
    match to.id {
        "°C" => kelvin.sub(&kelvin_offset).ok(),
        "°F" => kelvin
            .sub(&kelvin_offset)
            .ok()?
            .mul(&ratio(9, 5)?)
            .ok()?
            .add(&Rat::from_int(32))
            .ok(),
        _ => Some(kelvin.clone()),
    }
}

/// Outcome of a temperature conversion.
pub(crate) enum Temperature {
    Value(Rat),
    /// The starting temperature is below absolute zero.
    BelowZero,
}

pub(crate) fn convert_temperature(amount: &Rat, from: &Unit, to: &Unit) -> Option<Temperature> {
    let kelvin = to_kelvin(amount, from)?;
    if kelvin.is_neg() {
        return Some(Temperature::BelowZero);
    }
    from_kelvin(&kelvin, to).map(Temperature::Value)
}

/// The temperature scale to take for a bare "degrees" given the target:
/// the one of the three that is not the target (Celsius for Kelvin).
pub(crate) fn assumed_scale(target: &Unit) -> Option<&'static Unit> {
    let id = match target.id {
        "°F" | "K" => "°C",
        "°C" => "°F",
        _ => return None,
    };
    TEMPERATURES.iter().find(|u| u.id == id)
}

/// The binary twin of a decimal data unit (GB -> GiB), when it has one.
pub(crate) fn binary_twin(unit: &Unit) -> Option<&'static Unit> {
    let id = match unit.id {
        "kB" => "KiB",
        "MB" => "MiB",
        "GB" => "GiB",
        "TB" => "TiB",
        _ => return None,
    };
    UNITS.iter().find(|u| u.id == id)
}

/// Whether a conversion involves a month or a year on one side only, so the
/// day count uses the calendar average.
pub(crate) fn uses_average_calendar(from: &Unit, to: &Unit) -> bool {
    let long = |u: &Unit| matches!(u.id, "month" | "year");
    from.category == Category::Time && to.category == Category::Time && (long(from) != long(to))
}

#[cfg(test)]
fn factor_is_positive(unit: &Unit) -> bool {
    !unit.factor().is_zero() && !unit.factor().is_neg()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> Option<&'static str> {
        match resolve(raw) {
            Resolved::Unit(u) => Some(u.id),
            _ => None,
        }
    }

    #[test]
    fn everyday_names_and_abbreviations_resolve() {
        let table = [
            ("km", "km"),
            ("Kilómetros", "km"),
            ("millas", "mi"),
            ("miles", "mi"),
            ("pulgadas", "in"),
            ("inches", "in"),
            ("feet", "ft"),
            ("pies", "ft"),
            ("libras", "lb"),
            ("pounds", "lb"),
            ("kilos", "kg"),
            ("gramos", "g"),
            ("litros", "l"),
            ("liters", "l"),
            ("galones", "gal"),
            ("US gallons", "gal"),
            ("fl oz", "floz"),
            ("fl. oz", "floz"),
            ("segundos", "s"),
            ("horas", "h"),
            ("días", "day"),
            ("años", "year"),
            ("megas", "MB"),
            ("gb", "GB"),
            ("GiB", "GiB"),
            ("Mb", "Mb"),
            ("mb", "MB"),
            ("B", "B"),
            ("km/h", "km/h"),
            ("millas por hora", "mph"),
            ("newtons", "N"), ("kilopondios", "kgf"), ("dinas", "dyn"), ("lbf", "lbf"),
            ("knots", "kn"),
            ("celsius", "°C"),
            ("°F", "°F"),
            ("c", "°C"),
            ("grados fahrenheit", "°F"),
            ("millas náuticas", "nmi"),
            ("nautical miles", "nmi"),
            ("toneladas", "t"),
        ];
        for (raw, want) in table {
            assert_eq!(id(raw), Some(want), "{raw}");
        }
    }

    #[test]
    fn known_but_unsupported_and_unknown_units() {
        assert!(matches!(resolve("euros"), Resolved::Currency));
        assert!(matches!(resolve("dólares"), Resolved::Currency));
        assert!(matches!(resolve("leguas cuadradas"), Resolved::Area));
        assert!(matches!(resolve("Mbps"), Resolved::DataRate));
        assert!(matches!(resolve("MB/s"), Resolved::DataRate));
        assert!(matches!(resolve("hertz"), Resolved::OtherCategory));
        assert!(matches!(resolve("flurbos"), Resolved::Unknown));
        assert!(matches!(resolve("grados"), Resolved::BareDegrees));
        assert!(matches!(resolve("degrees"), Resolved::BareDegrees));
        assert!(matches!(resolve(""), Resolved::Unknown));
    }

    #[test]
    fn every_factor_parses_to_a_positive_number() {
        for unit in UNITS.iter().chain(TEMPERATURES) {
            assert!(factor_is_positive(unit), "{}", unit.id);
        }
    }

    #[test]
    fn linear_conversions_are_exact() {
        let by = |s: &str| match resolve(s) {
            Resolved::Unit(u) => u,
            _ => panic!("{s}"),
        };
        let five = Rat::from_int(5);
        let cm = convert_linear(&five, by("in"), by("cm")).unwrap();
        assert_eq!(cm, Rat::from_decimal(false, "127", -1).unwrap());
        let m = convert_linear(&Rat::from_int(5), by("nmi"), by("m")).unwrap();
        assert_eq!(m, Rat::from_int(9260));
        let two_years = convert_linear(&Rat::from_int(2), by("year"), by("day")).unwrap();
        assert_eq!(two_years, Rat::from_decimal(false, "730485", -3).unwrap());
        assert_eq!(
            convert_linear(&Rat::from_int(1), by("year"), by("month")).unwrap(),
            Rat::from_int(12)
        );
        assert_eq!(
            convert_linear(&Rat::from_int(8), by("Mb"), by("MB")).unwrap(),
            Rat::from_int(1)
        );
        assert_eq!(
            convert_linear(&Rat::from_int(2), by("GiB"), by("MiB")).unwrap(),
            Rat::from_int(2048)
        );
        assert_eq!(
            convert_linear(&Rat::from_int(36), by("km/h"), by("m/s")).unwrap(),
            Rat::from_int(10)
        );
    }

    #[test]
    fn temperatures_convert_through_kelvin() {
        let by = |s: &str| match resolve(s) {
            Resolved::Unit(u) => u,
            _ => panic!("{s}"),
        };
        let value = |amount: i64, from: &str, to: &str| match convert_temperature(
            &Rat::from_int(amount),
            by(from),
            by(to),
        ) {
            Some(Temperature::Value(v)) => Some(v),
            _ => None,
        };
        assert_eq!(value(25, "c", "f"), Some(Rat::from_int(77)));
        assert_eq!(value(-40, "c", "f"), Some(Rat::from_int(-40)));
        assert_eq!(value(0, "c", "k"), Rat::from_decimal(false, "27315", -2).ok());
        assert_eq!(value(212, "f", "c"), Some(Rat::from_int(100)));
        assert!(matches!(
            convert_temperature(&Rat::from_int(-300), by("c"), by("k")),
            Some(Temperature::BelowZero)
        ));
        assert!(matches!(
            convert_temperature(&Rat::from_int(-460), by("f"), by("c")),
            Some(Temperature::BelowZero)
        ));
    }

    #[test]
    fn area_energy_pressure_power_angle_fuel_and_kitchen_units() {
        let id = |raw: &str| match resolve(raw) {
            Resolved::Unit(u) => Some(u.id),
            _ => None,
        };
        let table = [
            ("m2", "m²"), ("metros cuadrados", "m²"), ("ft2", "ft²"), ("pies cuadrados", "ft²"),
            ("hectáreas", "ha"), ("acres", "acre"), ("km²", "km²"), ("square miles", "mi²"),
            ("julios", "J"), ("kcal", "kcal"), ("kilovatios hora", "kWh"), ("btu", "BTU"),
            ("psi", "psi"), ("bares", "bar"), ("atmósferas", "atm"), ("hPa", "hPa"),
            ("mmHg", "mmHg"), ("vatios", "W"), ("kW", "kW"), ("caballos de vapor", "CV"),
            ("hp", "hp"), ("radianes", "rad"), ("vueltas", "turn"), ("mpg", "mpg"),
            ("l/100km", "l/100km"), ("litros cada 100 km", "l/100km"), ("km/l", "km/l"),
            ("tazas", "cup"), ("cucharadas", "tbsp"), ("cucharaditas", "tsp"), ("pints", "pt"),
            ("millas por hora", "mph"),
        ];
        for (raw, want) in table {
            assert_eq!(id(raw), Some(want), "{raw}");
        }
    }

    #[test]
    fn fuel_economy_is_inverse() {
        let unit = |raw: &str| match resolve(raw) {
            Resolved::Unit(u) => u,
            _ => panic!("{raw}"),
        };
        let l100 = unit("l/100km");
        let kml = unit("km/l");
        let five = Rat::from_int(5);
        assert_eq!(convert_fuel(&five, l100, kml), Some(Rat::from_int(20)));
        assert_eq!(convert_fuel(&Rat::from_int(20), kml, l100), Some(five));
        assert_eq!(convert_fuel(&Rat::from_int(0), l100, kml), None);
    }
}
