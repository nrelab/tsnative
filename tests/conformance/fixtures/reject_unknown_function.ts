# name: reject-unknown-function
# stdout:
# exit: 1
# tags: rejection,names
function main(): number {
    return missing(1);
}
