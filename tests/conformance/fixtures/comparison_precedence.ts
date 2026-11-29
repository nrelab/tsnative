# name: comparison-precedence
# stdout: 1\n
# exit: 0
# tags: boolean,precedence
function main(): number {
    if ((1 + 2 < 4) == (3 < 5)) {
        return 1;
    }
    return 0;
}
