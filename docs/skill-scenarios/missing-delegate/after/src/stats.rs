// <dc mean>
/// Returns the arithmetic mean.
pub fn mean(values: &[f64]) -> f64 {
    // <dc empty/>
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / values.len() as f64
}
// </dc mean>
