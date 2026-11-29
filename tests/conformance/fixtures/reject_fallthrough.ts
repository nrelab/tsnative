# name: reject_fallthrough
# stdout:
# exit: 1
# tags: rejection,control-flow
function main(): number {
    if (true) {
        return 1;
    }
}
