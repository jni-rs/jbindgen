package com.example;

public class AccessorCollisions {
    public int foo;
    public int bar;
    public int value;
    public int __offset;
    public static final int count = 10;

    public int foo() { return foo + 1; }
    public int foo_() { return foo + 2; }
    public void setFoo(int value) { foo = value * 2; }
    public void setFoo_(int value) { foo = value * 3; }
    public void setBar(int value) { bar = value * 4; }
    public int value() { return value + 1; }
    public void __setOffset(int value) { __offset = value * 2; }
    public static int count() { return count + 1; }
}
