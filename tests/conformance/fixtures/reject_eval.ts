# name: reject_eval
# stdout:
# exit: 1
# tags: rejection,unsupported-expression
function main(): number {
    return eval(1);
}
