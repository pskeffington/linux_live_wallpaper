.pragma library

function withScreenDimensions(address, width, height) {
    return String(address).split("[[screenWidth]]").join(String(width))
        .split("[[screenHeight]]").join(String(height))
}
