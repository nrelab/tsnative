# name: reject_any
# stdout:
# exit: 1
# tags: rejection,unsupported-type
function main(): number {
    return 1;
}

function bad(value: any): number {
    return 1;
}
