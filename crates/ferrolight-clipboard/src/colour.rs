//! A copied colour written each way a style sheet can write it, for the Preview
//! and to copy it as.

/// A way of writing a colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notation {
    /// `#F5A524`, or `#F5A52480` when it is not opaque.
    Hex,
    /// `rgb(245 165 36)`.
    Rgb,
    /// `hsl(37 91% 55%)`.
    Hsl,
    /// `oklch(78.2% 0.158 72.3)`.
    Oklch,
}

impl Notation {
    /// `colour`, given as `0xRRGGBBAA`, written this way.
    pub fn write(self, colour: u32) -> String {
        let [red, green, blue, alpha] = colour.to_be_bytes();
        let opaque = alpha == u8::MAX;
        if self == Notation::Hex {
            return if opaque {
                format!("#{:06X}", colour >> 8)
            } else {
                format!("#{colour:08X}")
            };
        }
        let share = |part: u8| f64::from(part) / 255.0;
        let parts = [share(red), share(green), share(blue)];
        let (name, written) = match self {
            Notation::Hex | Notation::Rgb => ("rgb", format!("{red} {green} {blue}")),
            Notation::Hsl => ("hsl", hsl(parts)),
            Notation::Oklch => ("oklch", oklch(parts)),
        };
        if opaque {
            format!("{name}({written})")
        } else {
            format!("{name}({written} / {:.0}%)", share(alpha) * 100.0)
        }
    }
}

fn hsl([red, green, blue]: [f64; 3]) -> String {
    let most = red.max(green).max(blue);
    let least = red.min(green).min(blue);
    let spread = most - least;
    let lightness = (most + least) / 2.0;
    let (hue, saturation) = if spread == 0.0 {
        (0.0, 0.0)
    } else {
        let sixth = if most == red {
            (green - blue) / spread
        } else if most == green {
            (blue - red) / spread + 2.0
        } else {
            (red - green) / spread + 4.0
        };
        let saturation = spread / (1.0 - (2.0 * lightness - 1.0).abs());
        (whole_turn((sixth * 60.0).round()), saturation)
    };
    format!(
        "{hue:.0} {:.0}% {:.0}%",
        saturation * 100.0,
        lightness * 100.0
    )
}

/// By the matrices of <https://www.w3.org/TR/css-color-4/#color-conversion-code>.
fn oklch(parts: [f64; 3]) -> String {
    let [red, green, blue] = parts.map(|part| {
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    let long = (0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue).cbrt();
    let medium = (0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue).cbrt();
    let short = (0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue).cbrt();
    let lightness = 0.2104542553 * long + 0.7936177850 * medium - 0.0040720468 * short;
    let a = 1.9779984951 * long - 2.4285922050 * medium + 0.4505937099 * short;
    let b = 0.0259040371 * long + 0.7827717662 * medium - 0.8086757660 * short;
    let chroma = (a.hypot(b) * 1000.0).round() / 1000.0;
    // A grey has no hue; what is left of one is a rounding error.
    let hue = if chroma == 0.0 {
        0.0
    } else {
        whole_turn((b.atan2(a).to_degrees().rem_euclid(360.0) * 10.0).round() / 10.0)
    };
    let lightness = (lightness * 1000.0).round() / 10.0;
    format!("{lightness}% {chroma} {hue}")
}

/// `degrees`, with a whole turn written as none.
fn whole_turn(degrees: f64) -> f64 {
    degrees.rem_euclid(360.0)
}

#[cfg(test)]
mod tests {
    use super::Notation::{self, Hex, Hsl, Oklch, Rgb};

    fn written(colour: u32) -> [String; 4] {
        [Hex, Rgb, Hsl, Oklch].map(|notation: Notation| notation.write(colour))
    }

    #[test]
    fn a_colour_is_written_every_way() {
        assert_eq!(
            written(0xF5A5_24FF),
            [
                "#F5A524",
                "rgb(245 165 36)",
                "hsl(37 91% 55%)",
                "oklch(78.2% 0.158 72.3)"
            ]
        );
        assert_eq!(
            written(0xFF00_00FF)[2..],
            ["hsl(0 100% 50%)", "oklch(62.8% 0.258 29.2)"]
        );
    }

    #[test]
    fn a_grey_has_no_hue() {
        assert_eq!(
            written(0xFFFF_FFFF)[2..],
            ["hsl(0 0% 100%)", "oklch(100% 0 0)"]
        );
        assert_eq!(written(0x0000_00FF)[2..], ["hsl(0 0% 0%)", "oklch(0% 0 0)"]);
        assert_eq!(
            written(0x8080_80FF)[2..],
            ["hsl(0 0% 50%)", "oklch(60% 0 0)"]
        );
    }

    #[test]
    fn a_colour_that_is_not_opaque_keeps_its_opacity() {
        assert_eq!(
            written(0xF5A5_2480),
            [
                "#F5A52480",
                "rgb(245 165 36 / 50%)",
                "hsl(37 91% 55% / 50%)",
                "oklch(78.2% 0.158 72.3 / 50%)"
            ]
        );
    }
}
