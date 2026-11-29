# name: reject-bad-condition
# stdout:
# exit: 1
# tags: rejection,types
function main(): number {
    if (1) {
        return 1;
    }
    return 0;
}
