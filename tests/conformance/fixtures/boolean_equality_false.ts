# name: boolean-equality-false
# stdout: 0\n
# exit: 0
# tags: boolean,equality
function main(): number {
    if ((1 < 2) == (4 < 3)) {
        return 1;
    }
    return 0;
}
