# name: branch_less
# stdout: 7\n
# exit: 0
# tags: control-flow,comparison
function main(): number {
    if (2 < 3) {
        return 7;
    }
    return 9;
}
