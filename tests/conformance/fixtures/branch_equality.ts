# name: branch_equality
# stdout: 8\n
# exit: 0
# tags: control-flow,equality,precedence
function main(): number {
    if (1 + 2 * 3 == 7) {
        return 8;
    }
    return 9;
}
