//! Order in which the values of a smooth grid are stored. The bake uses this file too.

/// Nodes this far apart come first
const FAR: usize = 16;

/// Sets every node of a grid, each after others that it lies between. `f` is told which node it is and what
/// those others lead to expect there, and gives the value.
pub fn walk(n: [usize; 3], v: &mut [i32], mut f: impl FnMut(usize, i32) -> i32) {
    let row = [n[1] * n[2], n[2], 1];
    for x in (0..n[0]).step_by(FAR) {
        for y in (0..n[1]).step_by(FAR) {
            for z in (0..n[2]).step_by(FAR) {
                let i = x * row[0] + y * row[1] + z;
                let before = [(z, 2), (y, 1), (x, 0)].iter().find(|a| a.0 > 0).map(|a| v[i - FAR * row[a.1]]);
                v[i] = f(i, before.unwrap_or(0));
            }
        }
    }
    let mut far = FAR;
    while far > 1 {
        let near = far / 2;
        for axis in 0..3 {
            let step: [usize; 3] = std::array::from_fn(|a| if a < axis { near } else { far });
            let from: [usize; 3] = std::array::from_fn(|a| if a == axis { near } else { 0 });
            let to = near * row[axis];
            for x in (from[0]..n[0]).step_by(step[0]) {
                for y in (from[1]..n[1]).step_by(step[1]) {
                    for z in (from[2]..n[2]).step_by(step[2]) {
                        let i = x * row[0] + y * row[1] + z;
                        let c = [x, y, z][axis];
                        let a = v[i - to];
                        let guess = if c + near >= n[axis] {
                            a
                        } else if c >= 3 * near && c + 3 * near < n[axis] {
                            (9 * (a + v[i + to]) - v[i - 3 * to] - v[i + 3 * to] + 8) >> 4
                        } else {
                            (a + v[i + to] + 1) >> 1
                        };
                        v[i] = f(i, guess);
                    }
                }
            }
        }
        far = near;
    }
}
