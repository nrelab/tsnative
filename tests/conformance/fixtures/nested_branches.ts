# name: nested-branches
# stdout: 2\n
# exit: 0
# tags: control-flow,branches
function classify(n: number): number {
    if (n < 2) {
        if (n < 1) {
            return 0;
        }
        return 1;
    }
    if (n < 4) {
        return 2;
    }
    return 3;
}

function main(): number {
    return classify(3);
}
