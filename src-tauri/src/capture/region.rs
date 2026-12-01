//! Sélection de zone (jalon G) : géométrie pure + recadrage.
//!
//! Aucune API système ici : deux fonctions pures, entièrement testables, qui
//! transforment une paire de coins (coordonnées **logiques** de l'overlay) en un
//! rectangle **physique** borné dans l'image, puis recadrent l'image gelée.

use crate::capture::CaptureImage;

/// Taille physique minimale (px) d'une sélection. En dessous, on considère un
/// clic accidentel : la sélection est ignorée.
pub const MIN_SIDE: i32 = 4;

/// Rectangle en pixels entiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Convertit deux coins **logiques** (CSS px) en un rectangle **physique**
/// (pixels de l'image gelée), borné dans `bounds_w × bounds_h`.
///
/// - le sens du tracé n'importe pas (`min`/`max` des deux coins) ;
/// - `scale` applique la conversion logique → physique (DPI Windows) ;
/// - renvoie `None` si un côté fait moins de `MIN_SIDE` px, ou si la sélection
///   tombe entièrement hors de l'image.
pub fn normalize_rect(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    scale: f64,
    bounds_w: i32,
    bounds_h: i32,
) -> Option<Rect> {
    // Ordre indifférent : on prend les bornes des deux coins.
    let (lx, rx) = (x0.min(x1), x0.max(x1));
    let (ty, by) = (y0.min(y1), y0.max(y1));

    // Logique -> physique.
    let px = (lx as f64 * scale).round() as i32;
    let py = (ty as f64 * scale).round() as i32;
    let pw = ((rx - lx) as f64 * scale).round() as i32;
    let ph = ((by - ty) as f64 * scale).round() as i32;

    // Bornage dans l'image.
    let x = px.clamp(0, bounds_w);
    let y = py.clamp(0, bounds_h);
    let width = pw.min(bounds_w - x);
    let height = ph.min(bounds_h - y);

    if width < MIN_SIDE || height < MIN_SIDE {
        return None;
    }
    Some(Rect {
        x,
        y,
        width,
        height,
    })
}

/// Recadre `image` sur `rect` (copie du sous-rectangle BGRA).
///
/// Précondition : `rect` est entièrement dans l'image (garanti par
/// `normalize_rect`).
pub fn crop(image: &CaptureImage, rect: Rect) -> CaptureImage {
    let stride = image.width as usize * 4;
    let row_bytes = rect.width as usize * 4;
    let mut pixels = Vec::with_capacity(row_bytes * rect.height as usize);

    for row in 0..rect.height as usize {
        let start = (rect.y as usize + row) * stride + rect.x as usize * 4;
        pixels.extend_from_slice(&image.pixels[start..start + row_bytes]);
    }

    CaptureImage {
        width: rect.width,
        height: rect.height,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Image de test dont chaque pixel encode ses coordonnées (x, y).
    fn sample(w: i32, h: i32) -> CaptureImage {
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                pixels.push((x & 0xff) as u8);
                pixels.push((y & 0xff) as u8);
                pixels.push(0);
                pixels.push(255);
            }
        }
        CaptureImage {
            width: w,
            height: h,
            pixels,
        }
    }

    #[test]
    fn draws_in_any_direction() {
        // Tracé de bas-droite vers haut-gauche : même rectangle.
        let a = normalize_rect(120, 80, 20, 10, 1.0, 200, 200).unwrap();
        let b = normalize_rect(20, 10, 120, 80, 1.0, 200, 200).unwrap();
        assert_eq!(a, b);
        assert_eq!(
            a,
            Rect {
                x: 20,
                y: 10,
                width: 100,
                height: 70
            }
        );
    }

    #[test]
    fn applies_the_scale() {
        // 100 px logiques à 150 % → 150 px physiques.
        let r = normalize_rect(10, 10, 110, 60, 1.5, 1920, 1080).unwrap();
        assert_eq!(
            r,
            Rect {
                x: 15,
                y: 15,
                width: 150,
                height: 75
            }
        );
    }

    #[test]
    fn clamps_to_the_image() {
        // Sélection qui dépasse : bornée au bord bas-droit de l'image.
        let r = normalize_rect(1900, 1000, 5000, 5000, 1.0, 1920, 1080).unwrap();
        assert_eq!(r.x, 1900);
        assert_eq!(r.y, 1000);
        assert_eq!(r.width, 20);
        assert_eq!(r.height, 80);
    }

    #[test]
    fn rejects_a_tiny_selection() {
        assert!(normalize_rect(10, 10, 11, 11, 1.0, 200, 200).is_none());
        assert!(normalize_rect(10, 10, 12, 40, 1.0, 200, 200).is_none());
    }

    #[test]
    fn crop_extracts_the_right_region() {
        let img = sample(10, 10);
        let sub = crop(
            &img,
            Rect {
                x: 2,
                y: 3,
                width: 4,
                height: 5,
            },
        );
        assert_eq!(sub.width, 4);
        assert_eq!(sub.height, 5);
        // Premier pixel du sous-rectangle = pixel (2, 3) de l'original.
        assert_eq!(sub.pixels[0], 2);
        assert_eq!(sub.pixels[1], 3);
        // Dernier pixel = (5, 7).
        let last = sub.pixels.len() - 4;
        assert_eq!(sub.pixels[last], 5);
        assert_eq!(sub.pixels[last + 1], 7);
    }
}
