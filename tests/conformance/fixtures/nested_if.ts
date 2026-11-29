# name: nested_if
# stdout: 1\n
# exit: 0
# tags: control-flow,nested
function classify(n: number): number {
    if (n < 2) {
        if (n < 1) {
            return 0;
        }
        return 1;
    }
    return 2;
}

function main(): number {
    return classify(1);
}
