pub fn opaque<T>(value: T) -> T {
    std::hint::black_box(value)
}
