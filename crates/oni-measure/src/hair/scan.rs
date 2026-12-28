//! The scan as a hair is followed on it: the channels' mean natural log light, read a page at a time where it is asked.

/// A page's side: small enough that a click reads little of the scan, large enough that a long hair asks few.
const SIDE: usize = 256;

/// Reads the scan's mean log light over left, top, width and height; a window of no pixel only asks whether it is still wanted.
pub type Read<'a> = &'a dyn Fn([usize; 4]) -> Result<Vec<f32>, String>;

pub struct Scan<'a> {
    pub size: (usize, usize),
    read: Read<'a>,
    pages: Vec<Option<Vec<f32>>>,
}

impl<'a> Scan<'a> {
    pub fn new(size: (usize, usize), read: Read<'a>) -> Self {
        Scan { size, read, pages: vec![None; size.0.div_ceil(SIDE) * size.1.div_ceil(SIDE)] }
    }

    /// Asks for no pixel, so a search that reads no new film still learns it is wanted no more.
    pub fn wanted(&self) -> Result<(), String> {
        (self.read)([0; 4]).map(drop)
    }

    /// Whether a place lies on the scan, its edge pixels whole.
    pub fn holds(&self, (x, y): (f64, f64)) -> bool {
        x > -0.5 && y > -0.5 && x < self.size.0 as f64 - 0.5 && y < self.size.1 as f64 - 0.5
    }

    /// The width of the pages at column `px` of them.
    fn wide(&self, px: usize) -> usize {
        SIDE.min(self.size.0 - px * SIDE)
    }

    fn page(&mut self, px: usize, py: usize) -> Result<&[f32], String> {
        let at = py * self.size.0.div_ceil(SIDE) + px;
        if self.pages[at].is_none() {
            let (w, h) = (self.wide(px), SIDE.min(self.size.1 - py * SIDE));
            let page = (self.read)([px * SIDE, py * SIDE, w, h])?;
            if page.len() != w * h {
                return Err("the scan gave another size than asked".into());
            }
            self.pages[at] = Some(page);
        }
        Ok(self.pages[at].as_ref().expect("read above"))
    }

    fn pixel(&mut self, x: usize, y: usize) -> Result<f32, String> {
        let wide = self.wide(x / SIDE);
        Ok(self.page(x / SIDE, y / SIDE)?[(y % SIDE) * wide + x % SIDE])
    }

    /// The light at a place between pixels, the edge's own past the scan.
    pub fn at(&mut self, x: f64, y: f64) -> Result<f64, String> {
        let (x, y) = (x.clamp(0.0, self.size.0 as f64 - 1.0), y.clamp(0.0, self.size.1 as f64 - 1.0));
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.size.0 - 1), (y0 + 1).min(self.size.1 - 1));
        let (fx, fy) = (x - x0 as f64, y - y0 as f64);
        let [a, b, c, d] = [self.pixel(x0, y0)?, self.pixel(x1, y0)?, self.pixel(x0, y1)?, self.pixel(x1, y1)?].map(f64::from);
        Ok((a * (1.0 - fx) + b * fx) * (1.0 - fy) + (c * (1.0 - fx) + d * fx) * fy)
    }

    /// `width` by `height` pixels from `left` and `top`, the scan mirrored past its edges.
    pub fn block(&mut self, (left, top): (isize, isize), (width, height): (usize, usize)) -> Result<Vec<f32>, String> {
        let mirrored = |i: isize, n: usize| {
            let n = n as isize;
            let i = i.rem_euclid((2 * n - 2).max(1));
            (if i < n { i } else { 2 * n - 2 - i }) as usize
        };
        let columns: Vec<usize> = (0..width as isize).map(|x| mirrored(left + x, self.size.0)).collect();
        let mut out = Vec::with_capacity(width * height);
        for y in 0..height as isize {
            let y = mirrored(top + y, self.size.1);
            for run in columns.chunk_by(|a, b| a / SIDE == b / SIDE) {
                let (px, wide) = (run[0] / SIDE, self.wide(run[0] / SIDE));
                let row = &self.page(px, y / SIDE)?[(y % SIDE) * wide..][..wide];
                out.extend(run.iter().map(|x| row[x % SIDE]));
            }
        }
        Ok(out)
    }
}
