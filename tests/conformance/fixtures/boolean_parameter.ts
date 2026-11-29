# name: boolean_parameter
# stdout: 4\n
# exit: 0
# tags: control-flow,boolean
function choose(flag: boolean): number {
    if (flag) {
        return 3;
    }
    return 4;
}

function main(): number {
    return choose(false);
}
