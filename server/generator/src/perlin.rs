//! Implémentation du bruit de Perlin (2D) en Rust, sans dépendance externe.
//!
//! Basé sur l'algorithme "Improved Perlin Noise" de Ken Perlin (2002),
//! adapté ici en deux dimensions : table de permutation, fonction de
//! lissage (fade), interpolation, et gradients pseudo-aléatoires.

/// Petit générateur pseudo-aléatoire (xorshift64) utilisé uniquement
/// pour mélanger la table de permutation à partir script_test'une graine (seed).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        // xorshift ne fonctionne pas avec un état à zéro : on retombe
        // sur une constante non nulle dans ce cas.
        Rng(if seed == 0 { 0x9E3779B97F4A7C15 } else { seed })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        (self.next_u64() % bound as u64) as usize
    }
}

/// Générateur de bruit de Perlin 2D.
///
/// Créer une instance avec [`PerlinNoise::new`] en donnant une graine :
/// la même graine reproduira toujours exactement le même bruit.
pub struct PerlinNoise {
    /// Table de permutation dupliquée (512 = 2 x 256) pour éviter
    /// script_test'avoir à faire un modulo lors des accès aux coins de la grille.
    perm: [u8; 512],
}

impl PerlinNoise {
    pub fn new(seed: u64) -> Self {
        let mut p: [u8; 256] = [0; 256];
        for (i, slot) in p.iter_mut().enumerate() {
            *slot = i as u8;
        }

        // Mélange de Fisher-Yates, déterministe pour une graine donnée.
        let mut rng = Rng::new(seed);
        for i in (1..256).rev() {
            let j = rng.next_usize(i + 1);
            p.swap(i, j);
        }

        let mut perm = [0u8; 512];
        for (i, slot) in perm.iter_mut().enumerate() {
            *slot = p[i % 256];
        }

        PerlinNoise { perm }
    }

    /// Fonction de lissage de Perlin : 6t^5 - 15t^4 + 10t^3.
    /// Ses dérivées première et seconde sont nulles en 0 et en 1,
    /// ce qui évite les discontinuités visibles aux bords des cellules.
    fn fade(t: f64) -> f64 {
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
    }

    /// Interpolation linéaire entre `a` et `b`.
    fn lerp(a: f64, b: f64, t: f64) -> f64 {
        a + t * (b - a)
    }

    /// Produit scalaire entre un vecteur gradient (choisi selon `hash`,
    /// parmi 8 directions) et le vecteur (x, y) allant du coin de la
    /// grille jusqu'au point considéré.
    fn grad(hash: u8, x: f64, y: f64) -> f64 {
        match hash & 7 {
            0 => x + y,
            1 => -x + y,
            2 => x - y,
            3 => -x - y,
            4 => x,
            5 => -x,
            6 => y,
            _ => -y,
        }
    }

    /// Valeur de bruit de Perlin 2D au point (x, y).
    /// Le résultat est compris (en pratique) dans l'intervalle [-1.0, 1.0].
    pub fn noise2d(&self, x: f64, y: f64) -> f64 {
        // Coordonnées (repliées sur 0..256) de la cellule de la grille.
        let xi = (x.floor() as i32).rem_euclid(256) as usize;
        let yi = (y.floor() as i32).rem_euclid(256) as usize;

        // Position relative à l'intérieur de la cellule, dans [0, 1).
        let xf = x - x.floor();
        let yf = y - y.floor();

        // Courbes de lissage appliquées aux coordonnées locales.
        let u = Self::fade(xf);
        let v = Self::fade(yf);

        // Hash des 4 coins de la cellule à partir de la table de permutation.
        let aa = self.perm[self.perm[xi] as usize + yi];
        let ab = self.perm[self.perm[xi] as usize + yi + 1];
        let ba = self.perm[self.perm[xi + 1] as usize + yi];
        let bb = self.perm[self.perm[xi + 1] as usize + yi + 1];

        // Bruit aux 4 coins, puis double interpolation (bilinéaire lissée).
        let x1 = Self::lerp(
            Self::grad(aa, xf, yf),
            Self::grad(ba, xf - 1.0, yf),
            u,
        );
        let x2 = Self::lerp(
            Self::grad(ab, xf, yf - 1.0),
            Self::grad(bb, xf - 1.0, yf - 1.0),
            u,
        );

        Self::lerp(x1, x2, v)
    }

    /// Bruit fractal (fBm, "fractional Brownian motion") : somme de
    /// plusieurs octaves de bruit de Perlin à fréquences croissantes et
    /// amplitudes décroissantes. Donne un résultat plus riche et plus
    /// naturel (terrains, nuages, textures...). Le résultat est normalisé
    /// pour rester dans [-1.0, 1.0].
    pub fn fbm(&self, x: f64, y: f64, octaves: u32, persistence: f64) -> f64 {
        let mut total = 0.0;
        let mut frequency = 1.0;
        let mut amplitude = 1.0;
        let mut max_value = 0.0;

        for _ in 0..octaves {
            total += self.noise2d(x * frequency, y * frequency) * amplitude;
            max_value += amplitude;
            amplitude *= persistence;
            frequency *= 2.0;
        }

        total / max_value
    }
}