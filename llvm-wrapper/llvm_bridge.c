#include <llvm-c/Analysis.h>
#include <llvm-c/Core.h>
#include <llvm-c/IRReader.h>
#include <stdio.h>
#include <stdlib.h>

#define INPUT_LIMIT (1024 * 1024)

int safe_dragon_verify_stdin(void) {
    char *source = malloc(INPUT_LIMIT + 1);
    if (!source) {
        fputs("cannot allocate input buffer\n", stderr);
        return 2;
    }
    size_t size = fread(source, 1, INPUT_LIMIT + 1, stdin);
    if (ferror(stdin) || size > INPUT_LIMIT) {
        fputs("cannot read input or input exceeds 1 MiB\n", stderr);
        free(source);
        return 2;
    }
    LLVMContextRef context = LLVMContextCreate();
    LLVMMemoryBufferRef input =
        LLVMCreateMemoryBufferWithMemoryRangeCopy(source, size, "stdin");
    free(source);
    LLVMModuleRef module = NULL;
    char *message = NULL;
    /* LLVMParseIRInContext consumes the memory buffer even on failure. */
    if (LLVMParseIRInContext(context, input, &module, &message)) {
        if (message) {
            fputs(message, stderr);
            LLVMDisposeMessage(message);
        }
        LLVMContextDispose(context);
        return 1;
    }
    int invalid = LLVMVerifyModule(module, LLVMReturnStatusAction, &message);
    if (message) {
        if (invalid) {
            fputs(message, stderr);
        }
        LLVMDisposeMessage(message);
    }
    LLVMDisposeModule(module);
    LLVMContextDispose(context);
    return invalid ? 1 : 0;
}
