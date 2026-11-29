# name: boolean-equality-true
# stdout: 1\n
# exit: 0
# tags: boolean,equality
function main(): number {
    if ((1 < 2) == (3 < 4)) {
        return 1;
    }
    return 0;
}
