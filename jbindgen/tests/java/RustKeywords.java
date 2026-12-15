package com.example;

public class RustKeywords {
    public static final int move = 42;
    public int type;

    public boolean match(int value) {
        return type == value;
    }

    public int self() {
        return type;
    }

    public int gen() {
        return gen(1);
    }

    public int gen(int increment) {
        return type + increment;
    }

    public native int async();
}
