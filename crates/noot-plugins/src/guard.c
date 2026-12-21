/* Catches a crash in a plugin, so that only the plugin stops. A crash is a signal of the
 * system. Its handler jumps back to where the plugin was called from. This is in C because
 * that jump is something which C has and Rust has not. */

#include <setjmp.h>
#include <signal.h>
#include <stddef.h>

static const int SIGNALS[] = {SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGABRT};
static struct sigaction before[NSIG];

/* The way out of the plugin that this thread is in, if it is in one. */
static __thread sigjmp_buf *way_out;

static void crashed(int signal, siginfo_t *about, void *context) {
    (void)about;
    (void)context;
    if (way_out) siglongjmp(*way_out, signal);
    /* It was not in a plugin: it happens again at once, as if this handler was not there. */
    sigaction(signal, &before[signal], NULL);
}

void noot_guard_set_up(void) {
    struct sigaction ours = {0};
    ours.sa_sigaction = crashed;
    /* The stack may be full, and another crash can come after this one. */
    ours.sa_flags = SA_SIGINFO | SA_ONSTACK | SA_NODEFER;
    sigemptyset(&ours.sa_mask);
    for (size_t i = 0; i < sizeof SIGNALS / sizeof *SIGNALS; i++) sigaction(SIGNALS[i], &ours, &before[SIGNALS[i]]);
}

/* Calls `work`. Gives 0, or the signal that it crashed with. */
int noot_guarded(void (*work)(void *), void *what) {
    sigjmp_buf here;
    sigjmp_buf *volatile outer = way_out;
    /* The handler does not change which signals are let through, so they are not kept: that
     * would be a call to the system for each chunk of sound. */
    int signal = sigsetjmp(here, 0);
    if (signal == 0) {
        way_out = &here;
        work(what);
    }
    way_out = outer;
    return signal;
}
